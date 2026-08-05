/*
 * Copyright (C) 2026 Mateusz Gruszczyński @linuxiarz.pl
 * Source-Available Code / Dual-Licensed.
 *
 * Free for non-commercial and evaluation use under terms of BSL/GPLv3.
 * Commercial or production use requires a valid paid license.
 * See LICENSE file in repository root for details.
 */

use super::*;

#[test]
fn workspace_password_event_reaches_the_workspace_page_and_its_notes() {
    let workspace_key = AppState::workspace_room_key("team");
    let note_prefix = "workspace:team/";

    assert!(workspace_password_event_channel(
        "workspace:team",
        &workspace_key,
        note_prefix,
    ));
    assert!(workspace_password_event_channel(
        "workspace:team/roadmap",
        &workspace_key,
        note_prefix,
    ));
    assert!(!workspace_password_event_channel(
        "workspace:team-two/roadmap",
        &workspace_key,
        note_prefix,
    ));
    assert!(!workspace_password_event_channel(
        "workspace:teams/roadmap",
        &workspace_key,
        note_prefix,
    ));
}
