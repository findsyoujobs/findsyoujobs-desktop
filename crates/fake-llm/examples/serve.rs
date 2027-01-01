//! Serves scripted replies to an app that runs by hand, as the recipe `ai-models.md` of the project
//! skill `verify-findsyoujobs` does. It gives 1 reply per request, in the order of its arguments,
//! and answers 599 after the last one. Each line of its input is 1 more reply. It ends when its input ends:
//!
//! `sleep 3600 | cargo run -p findsyoujobs-fake-llm --example serve -- models answer refused`
//!
//! `held` starts a reply that never ends. `scores` stands for every request after the replies in
//! front of it: a posting gets a score whose reasons quote it, a resume gets job titles, the
//! questions of a form get no answer, so the app asks the user each one, and any other request gets
//! `models` or `answer`. A resume with numbered lines gets a choice of those
//! lines, to tailor it. That choice puts the lines with a word of the guidance first and leaves out
//! the last line. Guidance that starts with `Add` stands for a model that lies: its answer holds
//! the guidance as a line of its own. `costly` is `scores` with each answer at $0.002, to reach a spend
//! limit. Each score prints a line, `score <title>`. `busy` asks the app to wait 10 minutes. A reply that
//! starts with `{` is the answer itself, such as 1 of Casey's.

use std::error::Error;
use std::io;

use findsyoujobs_fake_llm::{FakeLlm, Received, Reply};
use serde_json::{Value, json};

const TITLES: &str = r#"{"titles": ["Backend Engineer", "Platform Engineer", "Site Reliability Engineer", "Software Engineer"]}"#;
const CHEAP: f64 = 0.000_034;
const COSTLY: f64 = 0.002;
const MODELS: [&str; 2] = ["anthropic/claude-haiku-5.5", "a-model/from-the-fake-server"];

fn json_reply(status: u16, body: &Value) -> Reply {
    Reply::new(status, &[("content-type", "application/json")]).chunk(body.to_string())
}

fn models() -> Reply {
    let models: Vec<Value> = MODELS.iter().map(|id| json!({ "id": id })).collect();
    json_reply(200, &json!({ "data": models }))
}

fn answer(text: &str) -> Reply {
    answer_for(CHEAP, text)
}

fn answer_for(cost: f64, text: &str) -> Reply {
    let word = json!({ "model": MODELS[0], "choices": [{ "delta": { "content": text } }] });
    let end = json!({
        "model": MODELS[0],
        "choices": [{ "delta": {}, "finish_reason": "stop" }],
        "usage": { "prompt_tokens": 14, "completion_tokens": 4, "cost": cost },
    });
    Reply::stream().chunk(format!("data: {word}\n\ndata: {end}\n\ndata: [DONE]\n\n"))
}

fn reply(name: &str) -> Result<Reply, String> {
    match name {
        "models" => Ok(models()),
        "answer" => Ok(answer("ready")),
        "titles" => Ok(answer(TITLES)),
        "refused" => Ok(json_reply(
            401,
            &json!({ "error": { "code": 401, "message": "User not found." } }),
        )),
        "busy" => Ok(Reply::new(429, &[("retry-after", "600")]).chunk(
            json!({ "error": { "code": 429, "message": "Too many requests." } }).to_string(),
        )),
        _ if name.starts_with('{') => Ok(answer(name)),
        _ => Err(format!(
            "{name} is none of models, answer, titles, refused, busy, held, scores and costly"
        )),
    }
}

/// The score grows with the length of the title, so a list has high and low ones.
fn score(posting: &str) -> String {
    let title = posting.lines().next().unwrap_or_default();
    let score = 35 + title.len() * 7 % 61;
    let mut quotes = posting
        .lines()
        .map(|line| line.split_whitespace().take(8).collect::<Vec<_>>())
        .filter(|words| words.len() == 8)
        .map(|words| words.join(" ").replace(['"', '|'], " "));
    let fit = quotes.next().unwrap_or_else(|| title.to_owned());
    let gap = quotes.next().unwrap_or_else(|| title.to_owned());
    format!(
        "===SCORE===\n{score}\n===REASONS===\n\
         - fit | Your resume shows the work that this line names. | \"{fit}\"\n\
         - gap | Your resume does not name this. | \"{gap}\"\n\
         ===BREAKDOWN===\nThe fake server wrote this score.\n\n\
         | Requirement | Importance | Basis | Evidence in the resume | Match |\n\
         |---|---|---|---|---|\n| Python | high | stated | 5 years of Python | strong |\n\
         ===FACTORS===\nhard_requirements: 0.80 | Python and PostgreSQL\n\
         years: 0.60 | 5 years, and the posting asks for more\nlevel: 0.40 | below the level it asks for\n"
    )
}

fn chosen_lines(guidance: &str, resume: &str) -> String {
    if guidance.starts_with("Add") {
        return json!({ "lines": [{ "id": 1, "text": guidance }], "notes": [] }).to_string();
    }
    let wanted: Vec<String> = guidance
        .split(|letter: char| !letter.is_alphanumeric())
        .filter(|word| word.len() > 4)
        .map(str::to_lowercase)
        .collect();
    let mut lines: Vec<(u32, &str)> = resume
        .lines()
        .filter_map(|line| line.trim_start().strip_prefix('[')?.split_once(']'))
        .filter_map(|(number, text)| Some((number.parse().ok()?, text)))
        .collect();
    lines.pop();
    lines.sort_by_key(|(_, text)| {
        let text = text.to_lowercase();
        !wanted.iter().any(|word| text.contains(word))
    });
    let lines: Vec<Value> = lines
        .iter()
        .map(|(number, _)| json!({ "id": number }))
        .collect();
    let notes = ["The fake server chose these lines."];
    json!({ "lines": lines, "notes": notes }).to_string()
}

fn that_name_nobody(headings: &str) -> String {
    let asked: Vec<Value> = serde_json::from_str(headings).unwrap_or_default();
    let answers = asked
        .iter()
        .map(|one| json!({ "id": one["id"], "answer": "no person" }));
    json!({ "answers": answers.collect::<Vec<_>>() }).to_string()
}

fn scores(request: &Received, cost: f64) -> Reply {
    if request.path.ends_with("/models") {
        return models();
    }
    let asked = request.json().unwrap_or_default();
    if asked["messages"][0]["content"]
        .as_str()
        .is_some_and(|prompt| prompt.contains("name the job titles"))
    {
        return answer(TITLES);
    }
    let last = asked["messages"]
        .as_array()
        .and_then(|messages| messages.last()?["content"].as_str())
        .unwrap_or_default();
    if let Some((_, headings)) = last.split_once("=== HEADINGS ===\n") {
        return answer_for(cost, &that_name_nobody(headings));
    }
    if last.contains("=== QUESTIONS ===") {
        return answer_for(cost, r#"{"answers": []}"#);
    }
    let question = last.split_once("=== POSTING ===\nTitle: ");
    let Some((about, posting)) = question else {
        return answer("ready");
    };
    let (guidance, resume) = about.split_once("=== RESUME ===").unwrap_or(("", about));
    if resume.contains("\n[1] ") {
        let guidance = guidance.trim_start_matches("=== GUIDANCE ===").trim();
        return answer_for(cost, &chosen_lines(guidance, resume));
    }
    println!("score {}", posting.lines().next().unwrap_or_default());
    answer_for(cost, &score(posting))
}

#[tokio::main(flavor = "current_thread")]
async fn main() -> Result<(), Box<dyn Error>> {
    let fake = FakeLlm::start().await?;
    let url = fake.url().to_owned();
    let mut held = Vec::new();
    let mut play = move |name: &str| {
        match name {
            "scores" => fake.otherwise(|request| scores(request, CHEAP)),
            "costly" => fake.otherwise(|request| scores(request, COSTLY)),
            "held" => {
                let (reply, reached, release) = Reply::stream().hold();
                held.push((reached, release));
                fake.script(reply);
            }
            _ => fake.script(reply(name)?),
        }
        Ok::<(), String>(())
    };
    for name in std::env::args().skip(1) {
        play(&name)?;
    }
    println!("{url}");
    let input = tokio::task::spawn_blocking(move || {
        for line in io::stdin().lines() {
            play(&line.map_err(|error| error.to_string())?)?;
        }
        Ok::<(), String>(())
    });
    input.await??;
    Ok(())
}
