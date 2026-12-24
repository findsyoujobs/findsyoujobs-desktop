mod identity;
mod salary;
mod workplace;

type Checked = Result<(), Box<dyn std::error::Error>>;
