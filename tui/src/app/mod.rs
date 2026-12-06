pub mod actions;
pub mod state;

pub use state::*;

#[cfg(test)]
mod tests {
    use super::*;
    use turbotransfer_core::manifest::{TransferRole, TransferStatus};
    use turbotransfer_core::transfer::TransferSummary;
    use uuid::Uuid;

    #[test]
    fn test_four_workspaces_and_file_browser_reachable() {
        let mut app = AppState::new();
        let screens = [
            Screen::Hub,
            Screen::Activity,
            Screen::Tune,
            Screen::Settings,
            Screen::FileBrowser,
        ];

        for &screen in &screens {
            app.navigate_to(screen);
            assert_eq!(app.current_screen, screen);
        }
    }

    #[test]
    fn test_receive_persists_across_tab_switches() {
        let mut app = AppState::new();
        app.receive_armed = true;

        app.navigate_to(Screen::Activity);
        assert!(app.receive_armed);

        app.navigate_to(Screen::Tune);
        assert!(app.receive_armed);

        app.navigate_to(Screen::Settings);
        assert!(app.receive_armed);

        app.navigate_to(Screen::Hub);
        assert!(app.receive_armed);
    }

    #[test]
    fn test_activity_cursor_clamping_across_sub_tabs() {
        let mut app = AppState::new();
        app.cached_transfers = vec![
            TransferSummary {
                transfer_id: Uuid::new_v4(),
                file_name: "a.bin".to_string(),
                file_size: 1024,
                status: TransferStatus::Paused,
                role: TransferRole::Sender,
                peer_name: None,
            },
            TransferSummary {
                transfer_id: Uuid::new_v4(),
                file_name: "b.bin".to_string(),
                file_size: 2048,
                status: TransferStatus::Completed,
                role: TransferRole::Receiver,
                peer_name: None,
            },
            TransferSummary {
                transfer_id: Uuid::new_v4(),
                file_name: "c.bin".to_string(),
                file_size: 4096,
                status: TransferStatus::Completed,
                role: TransferRole::Sender,
                peer_name: None,
            },
        ];

        assert_eq!(app.filtered_activity_transfers().len(), 3);
        app.selected_transfer_index = 2;
        app.next_activity_tab(); // Resumable (1 item)
        assert_eq!(app.activity_tab, ActivityTab::Resumable);
        assert_eq!(app.filtered_activity_transfers().len(), 1);
        assert_eq!(app.selected_transfer_index, 0);

        app.next_activity_tab(); // Completed (2 items)
        assert_eq!(app.activity_tab, ActivityTab::Completed);
        assert_eq!(app.filtered_activity_transfers().len(), 2);
        app.selected_transfer_index = 5;
        app.clamp_activity_selection();
        assert_eq!(app.selected_transfer_index, 1);
    }

    #[tokio::test]
    async fn test_transfer_shortcuts() {
        let mut app = AppState::new();
        let test_id = Uuid::new_v4();
        app.active_transfer_id = Some(test_id);

        app.pause_active();
        assert!(app.status_message.as_ref().unwrap().contains("paused"));

        app.cancel_active();
        assert_eq!(app.active_transfer_id, None);
        assert!(app.status_message.as_ref().unwrap().contains("cancelled"));
    }

    #[test]
    fn test_file_browser_navigation_into_subfolder_and_parent() {
        let temp_dir = tempfile::tempdir().unwrap();
        let sub_dir = temp_dir.path().join("test_subfolder");
        std::fs::create_dir(&sub_dir).unwrap();
        let test_file = sub_dir.join("hello.txt");
        std::fs::write(&test_file, b"test content").unwrap();

        let mut app = AppState::new();
        app.browser_current_dir = temp_dir.path().to_path_buf();
        app.refresh_browser_entries();

        assert_eq!(app.browser_entries.len(), 1);
        assert_eq!(app.browser_selected_index, 0);

        app.browser_selected_index = 1;
        let selected_path = app.browser_entries[0].clone();
        assert!(selected_path.is_dir());
        app.browser_current_dir = selected_path;
        app.refresh_browser_entries();

        assert_eq!(app.browser_entries.len(), 1);
        assert_eq!(app.browser_entries[0].file_name().unwrap(), "hello.txt");
        assert_eq!(app.browser_selected_index, 0);

        let parent = app.browser_current_dir.parent().unwrap().to_path_buf();
        app.browser_current_dir = parent;
        app.refresh_browser_entries();

        assert_eq!(app.browser_entries.len(), 1);
        assert_eq!(app.browser_entries[0].file_name().unwrap(), "test_subfolder");
    }
}
