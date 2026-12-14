use laravel::db::Transaction;

pub(crate) async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("users", |table| {
            table.id();
            table.string("email").unique();
            table.string("password");
            table.remember_token();
            table.boolean("suspended").default(false);
        })
        .await
}
