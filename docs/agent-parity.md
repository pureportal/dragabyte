# Agent parity: dragabyte

| Layer | Count |
|---|---|
| Task tools | 4 |
| Operations listed as tools | 3 |
| Operations reachable through the catalog | 0 |
| View operations | 12 |
| Excluded operations | 20 |
| Operations in total | 35 |

## Task tools

- `get_item`
- `list_largest_items`
- `find_duplicates`
- `suggest_cleanup`

## Excluded

| Operation | Reason |
|---|---|
| `rename_item` | Agents read and clean up; renaming, copying and creating stay in the app. |
| `create_folder` | Agents read and clean up; renaming, copying and creating stay in the app. |
| `copy_item` | Agents read and clean up; renaming, copying and creating stay in the app. |
| `is_context_menu_enabled` | Explorer integration of this computer stays with the user. |
| `toggle_context_menu` | Explorer integration of this computer stays with the user. |
| `reset_context_menu` | Explorer integration of this computer stays with the user. |
| `collect_rename_items` | Agents read and clean up; renaming, copying and creating stay in the app. |
| `preview_empty_folders` | Empty folders are left to the app; agents get cleanup suggestions instead. |
| `remove_empty_folders_preview` | Empty folders are left to the app; agents get cleanup suggestions instead. |
| `get_settings` | Settings include the remote access token. |
| `update_settings` | Settings include the remote access token. |
| `remote_connect` | Scanning another computer needs its access token. |
| `remote_disconnect` | Scanning another computer needs its access token. |
| `remote_send` | Scanning another computer needs its access token. |
| `remote_status` | Scanning another computer needs its access token. |
| `get_tcp_status` | Scanning another computer needs its access token. |
| `batch_rename` | Agents read and clean up; renaming, copying and creating stay in the app. |
| `plan_upgrade` | Purchases stay with the user. |
| `plan_restore` | Purchases stay with the user. |
| `write_report` | Exporting a report is a paid app feature; agents read the same data through the scan tools. |

## Not used by any UI

None.
