#[derive(Debug, Clone)]
pub enum BackendEvent {
    Progress(String, f32), // message, percent
    Log(String),
    Success(String),
    Error(String),
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_backend_event_progress() {
        let event = BackendEvent::Progress("Downloading".to_string(), 50.0);
        assert!(matches!(event, BackendEvent::Progress(_, _)));

        // Test debug format
        let debug_str = format!("{:?}", event);
        assert!(debug_str.contains("Progress"));
        assert!(debug_str.contains("Downloading"));
    }

    #[test]
    fn test_backend_event_log() {
        let event = BackendEvent::Log("Info message".to_string());
        assert!(matches!(event, BackendEvent::Log(_)));

        let debug_str = format!("{:?}", event);
        assert!(debug_str.contains("Log"));
    }

    #[test]
    fn test_backend_event_success() {
        let event = BackendEvent::Success("Operation completed".to_string());
        assert!(matches!(event, BackendEvent::Success(_)));

        let debug_str = format!("{:?}", event);
        assert!(debug_str.contains("Success"));
    }

    #[test]
    fn test_backend_event_error() {
        let event = BackendEvent::Error("Something went wrong".to_string());
        assert!(matches!(event, BackendEvent::Error(_)));

        let debug_str = format!("{:?}", event);
        assert!(debug_str.contains("Error"));
    }

    #[test]
    fn test_backend_event_clone() {
        let event = BackendEvent::Progress("Test".to_string(), 75.0);
        let cloned = event.clone();

        assert!(matches!(cloned, BackendEvent::Progress(_, _)));
    }

    #[test]
    fn test_backend_event_debug() {
        // Verify Debug works for all variants
        let events = vec![
            BackendEvent::Progress("test".to_string(), 10.0),
            BackendEvent::Log("test".to_string()),
            BackendEvent::Success("test".to_string()),
            BackendEvent::Error("test".to_string()),
        ];

        for event in events {
            let debug_str = format!("{:?}", event);
            assert!(!debug_str.is_empty());
        }
    }
}
