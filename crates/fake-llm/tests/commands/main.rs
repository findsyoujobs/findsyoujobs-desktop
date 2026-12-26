//! The candidate's own command-line tools, each played by `src/bin/fake_cli.rs`. No test starts a real
//! one, so none can make a paid call. No test waits on real time: the deadlines run on the clock's seam.

mod app;
mod calls;
mod crash;
mod folder;
mod limits;
mod rig;
mod status;
