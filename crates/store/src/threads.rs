use std::any::Any;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::{Path, PathBuf};
use std::sync::{Mutex, PoisonError, mpsc};
use std::thread::{self, JoinHandle};

use rusqlite::{Connection, TransactionBehavior};
use tokio::sync::oneshot;

use crate::StoreError;

type Job = Box<dyn FnOnce(&mut Lane) + Send>;

enum Message {
    Run(Job),
    Close,
}

/// 1 connection, and how its thread opens it again after a job panicked.
pub(crate) struct Lane {
    pub folder: PathBuf,
    pub connection: Option<Connection>,
    pub connect: fn(&Path) -> rusqlite::Result<Connection>,
    pub transaction: TransactionBehavior,
}

/// 1 thread that owns 1 connection and runs its jobs in the order they were asked.
pub(crate) struct Worker {
    jobs: mpsc::Sender<Message>,
    thread: Mutex<Option<JoinHandle<()>>>,
}

impl Worker {
    pub fn start(mut lane: Lane) -> Self {
        let (jobs, asked) = mpsc::channel();
        let thread = thread::spawn(move || {
            while let Ok(Message::Run(job)) = asked.recv() {
                job(&mut lane);
            }
        });
        Self {
            jobs,
            thread: Mutex::new(Some(thread)),
        }
    }

    pub async fn call<T: Send + 'static>(
        &self,
        job: impl FnOnce(&Connection) -> Result<T, StoreError> + Send + 'static,
    ) -> Result<T, StoreError> {
        let (reply, answer) = oneshot::channel();
        let job: Job = Box::new(move |lane| {
            if let Err(Err(error)) = reply.send(lane.run(job)) {
                eprintln!("a store job failed after its caller left: {error}");
            }
        });
        self.jobs.send(Message::Run(job)).map_err(|_| closed())?;
        answer.await.map_err(|_| closed())?
    }

    pub fn close(&self) -> Result<(), StoreError> {
        let mut thread = self.thread.lock().unwrap_or_else(PoisonError::into_inner);
        let Some(thread) = thread.take() else {
            return Ok(());
        };
        self.jobs.send(Message::Close).map_err(|_| closed())?;
        thread.join().map_err(|panic| panicked(panic.as_ref()))
    }
}

impl Lane {
    fn run<T>(
        &mut self,
        job: impl FnOnce(&Connection) -> Result<T, StoreError>,
    ) -> Result<T, StoreError> {
        let mut db = match self.connection.take() {
            Some(db) => db,
            None => (self.connect)(&self.folder)?,
        };
        let answer = catch_unwind(AssertUnwindSafe(|| {
            let transaction = db.transaction_with_behavior(self.transaction)?;
            let answer = job(&transaction)?;
            transaction.commit()?;
            Ok(answer)
        }));
        match answer {
            Ok(answer) => {
                self.connection = Some(db);
                answer
            }
            Err(panic) => {
                drop(db);
                self.connection = Some((self.connect)(&self.folder).map_err(|error| {
                    StoreError::Panicked(format!(
                        "{}, then the database did not open again: {error}",
                        message(panic.as_ref())
                    ))
                })?);
                Err(panicked(panic.as_ref()))
            }
        }
    }
}

fn closed() -> StoreError {
    StoreError::Panicked("the store is closed".to_owned())
}

fn panicked(panic: &(dyn Any + Send)) -> StoreError {
    StoreError::Panicked(message(panic).to_owned())
}

fn message(panic: &(dyn Any + Send)) -> &str {
    match (panic.downcast_ref::<&str>(), panic.downcast_ref::<String>()) {
        (Some(text), _) => text,
        (_, Some(text)) => text,
        _ => "a panic with no text",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn r2_40_a_job_that_a_closing_thread_drops_answers_store_panicked() {
        let (jobs, asked) = mpsc::channel();
        let worker = Worker {
            jobs,
            thread: Mutex::new(None),
        };
        let (answer, ()) = tokio::join!(worker.call(|_| Ok(())), async {
            assert!(matches!(asked.try_recv(), Ok(Message::Run(_))));
        });
        assert!(matches!(answer, Err(StoreError::Panicked(_))));
    }
}
