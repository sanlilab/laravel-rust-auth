use laravel::db::AnyTransaction;

pub(crate) async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("two_factor_credentials", |table| {
            table.id();
            table.string("authenticatable_type");
            table.string("authenticatable_id");
            table.text("secret");
            table.timestamp("confirmed_at").nullable();
            table.big_integer("last_used_step").nullable();
            table.timestamps();

            table.unique(["authenticatable_type", "authenticatable_id"]);
        })
        .await
}
