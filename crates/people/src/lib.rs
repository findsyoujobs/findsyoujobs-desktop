//! What the app and the module of a people site say to each other. Every message is plain data, so the
//! module can move to a program of its own.

mod budget;
mod channel;
mod message;

pub use budget::{Budget, Choices, Membership, Meter, Window};
pub use channel::{AppEnd, ModuleEnd, channel};
pub use message::{
    Act, Arrival, Ask, Broke, Card, Company, Fault, Found, FromModule, Line, Move, Outcome, Person,
    Request, Stroke, Talk, ToModule, Turn, Who, Why,
};
