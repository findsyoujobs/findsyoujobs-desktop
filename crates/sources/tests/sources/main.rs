mod filters;
mod identity;
mod salary;
mod trust;
mod workplace;

type Checked = Result<(), Box<dyn std::error::Error>>;
