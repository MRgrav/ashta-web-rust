use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("page_visits", |table| {
            table.uuid("uuid").primary();
            table
                .foreign_uuid("school_id")
                .references("school_configs")
                .column("uuid");
            table.string("ip_address");
            table.string("ext").nullable();
            table.timestamps();
        })
        .await
}
