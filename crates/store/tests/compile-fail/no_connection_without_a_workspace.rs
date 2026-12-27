// A query needs a connection, and only `begin` gives one, for one workspace.
async fn every_member_of_every_workspace(store: growthos_store::Store) {
    let _ = sqlx::query("select * from app.members")
        .execute(&store.pool)
        .await;
}

fn main() {}
