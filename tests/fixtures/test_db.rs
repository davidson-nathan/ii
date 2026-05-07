//! Test fixtures for integration tests
//!
//! Reusable components for testing install/update/remove workflows

use tempfile::TempDir;
use rusqlite::Connection;

/// Test database wrapper with migrations
pub struct TestDatabase {
    pub db: Connection,
    _temp_dir: TempDir,
}

impl TestDatabase {
    /// Create a new in-memory test database with migrations run
    pub fn new() -> Result<Self, Box<dyn std::error::Error>> {
        let temp_dir = TempDir::new()?;
        let db_path = temp_dir.path().join("test.db");
        let db = Connection::open(&db_path)?;
        
        // Run migrations - import schema module
        ii::core::schema::run_migrations(&db)?;
        
        Ok(TestDatabase {
            db,
            _temp_dir: temp_dir,
        })
    }
    
    /// Get a History instance for this test database
    pub fn history(&self) -> ii::core::history::History {
        ii::core::history::History::new_with_db(self.db.clone())
    }
}

/// Convenience function to create test database
#[cfg(test)]
pub fn test_database() -> Result<TestDatabase, Box<dyn std::error::Error>> {
    TestDatabase::new()
}