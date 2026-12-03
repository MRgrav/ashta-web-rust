use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("notices", |table| {
            table.uuid("uuid").primary();
            table
                .foreign_uuid("school_id")
                .references("school_configs")
                .column("uuid")
                .cascade_on_delete();
            table.string("title");
            table.jsonb("content").nullable();
            table.boolean("is_active").default(true);
            table.timestamps();
        })
        .await
}
