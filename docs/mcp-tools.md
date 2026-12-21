# Dragabyte MCP tools

Generated from `openapi/dragabyte.tools.json`.

## Tools

| Tool | Title | Access | Description |
|---|---|---|---|
| `list_drives` | List drives | Read | The drives of this computer with their total and free space. |
| `scan_folder` | Scan a folder | Read | Scans a folder and everything in it, then returns its size, file and folder counts and its ten largest entries; list_largest_items lists every file or folder by size. |
| `get_item` | Get a file or folder | Read | Size, modification time and, for a scanned folder, file and folder counts of one file or folder. |
| `list_largest_items` | List the largest items | Read | Files or folders anywhere inside a folder by size, largest first, so the last page ends with the smallest. |
| `find_duplicates` | Find duplicate files | Read | Groups of files inside a folder with identical content, the groups that free the most space first. |
| `suggest_cleanup` | Suggest what to clean up | Read | Caches, temporary files, build output, old large files and installers in Downloads inside a folder, largest first, each with the reason. |
| `delete_item` | Move to the recycle bin | Write, destructive | Moves a file or folder to the recycle bin (the Trash on macOS and Linux) after the user confirms. |
