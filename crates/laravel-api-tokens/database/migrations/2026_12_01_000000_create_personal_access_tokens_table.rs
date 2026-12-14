use laravel::db::Transaction;

pub(crate) async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("personal_access_tokens", |table| {
            table.id();
            table.string("tokenable_type");
            table.string("tokenable_id");
            table.string("name");
            table.string("token").length(64).unique();
            table.json("abilities");
            table.timestamp("last_used_at").nullable();
            table.timestamp("expires_at").nullable().index();
            table.timestamps();

            table.index(["tokenable_type", "tokenable_id"]);
        })
        .await
}
