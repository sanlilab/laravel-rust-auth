use laravel::db::AnyTransaction;

pub(crate) async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("two_factor_recovery_codes", |table| {
            table.id();
            table
                .foreign_id("two_factor_credential_id")
                .constrained()
                .cascade_on_delete();
            table.string("code").length(64);
            table.timestamp("used_at").nullable();
            table.timestamps();
        })
        .await
}
