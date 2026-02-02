// Aggregator to include unit tests under `tests/unit/` so Cargo runs them.
// Keep original files in `tests/unit/` untouched. `common.rs` is exposed
// as a module so other included test files can call `common::setup_sqlite()`.

mod common {
	include!("unit/common.rs");
}

mod db_init_integration {
	include!("unit/db_init_integration.rs");
}

mod db_logs {
	include!("unit/db_logs.rs");
}

mod rate_limit {
	include!("unit/rate_limit.rs");
}
