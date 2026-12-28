use std::convert::Infallible;

use growthos_connect::{Does, Trouble};
use growthos_gate::Approved;

struct Post(&'static str);

/// A service that only repeats what it was told to do.
struct Echo;

impl Does<Post> for Echo {
    type Done = &'static str;
    type Failure = Infallible;

    async fn run(&self, approved: Approved<Post>) -> Result<&'static str, Trouble<Infallible>> {
        Ok(approved.into_action().0)
    }
}

#[tokio::test]
async fn r04_gate_types_an_approved_action_reaches_the_service() {
    let approved = Approved::without_the_owner(Post("hello"));
    assert_eq!(Echo.run(approved).await, Ok("hello"));
}

#[test]
fn r04_gate_types_a_service_used_without_an_approval_does_not_compile() {
    let cases = trybuild::TestCases::new();
    cases.compile_fail("tests/compile-fail/*.rs");
    cases.pass("tests/compiles/*.rs");
}
