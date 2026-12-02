use laravel::db::AnyTransaction;

pub(crate) async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("passkeys", |table| {
            table.id();
            table.string("authenticatable_type");
            table.string("authenticatable_id");
            table.string("user_handle").length(36).index();
            table.string("credential_id").length(64).unique();
            table.string("name");
            table.json("credential");
            table.big_integer("sign_count").default(0);
            table.timestamp("last_used_at").nullable();
            table.timestamps();

            table.index(["authenticatable_type", "authenticatable_id"]);
        })
        .await
}
