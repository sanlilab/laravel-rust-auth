use laravel::db::AnyTransaction;

pub(crate) async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("admins", |table| {
            table.id();
            table.string("email").unique();
            table.string("password");
            table.remember_token();
        })
        .await
}
