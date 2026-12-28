// A service takes what the gate approved, not what somebody wants.
use growthos_connect::Does;

struct Post;

async fn post(service: impl Does<Post>) {
    let _ = service.run(Post).await;
}

fn main() {}
