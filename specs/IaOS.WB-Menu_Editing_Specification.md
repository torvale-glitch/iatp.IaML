# IaML MenuConfig (`.mcfg`) Specification
**Document Status:** Working Specification (IaOS Workbench Runtime)  
**File Extension:** `.mcfg` (stored under `<workspace_root>/menus/`)  
**Target Parser & Renderer:** Rust `load_menu_config` (`McfgScanner` + Pass 2 sub-item parser) and Workbench `renderMenus` / `dispatchMenuAction`

---

## 1. Document Overview & Conformance

An **IaML MenuConfig (`.mcfg`)** profile is a plain-text configuration file that defines hot-swappable top-level menus, menu items, keyboard shortcuts, nested flyout sub-items, and dispatched actions in the **IaOS Workbench**.

### 1.1 Conformance & Parsing Rules
* **Encoding & Line Endings:** UTF-8 text (`\n` or `\r\n` line endings).
* **Comments & Blank Lines:** Lines that are empty or start with `#` (after trimming leading whitespace) are ignored during Pass 2 line scanning.
* **Quotes & Escapes:** Argument values commonly use double quotes (`"..."`) or single quotes (`'...'`). Escape sequences such as `\n` and `\t` are normalized into newlines and tabs when loading values.
* **Two-Pass Ingestion (`load_menu_config`):**
  1. **Pass 1 (`McfgScanner`):** Scans profile identity, `:Menu.` declarations, and `:Item.` declarations along with their shortcuts and actions into `menu_registry`.
  2. **Pass 2 (Line Scanner):** Walks lines to match `:Menu.` and `:Item.` contexts and attach `:SubItem.` entries, `:Shortcut.` metadata, and `:Action. ->` targets onto `MCFGItem.sub_items`.

---

## 2. Syntax Notation & Conventions

In this specification:
* `:Code.Prefix.` denotes a directive or structural tag.
* `<string>` denotes a text label, identifier, file path, or template payload.
* `[...]` denotes an optional element, attribute, or argument.
* `| ` separates alternative forms or payload fields.

---

## 3. Document & Structural Elements

### 3.1 `:IaML.MenuConfig.Profile.` *(Document Header Element)*
**Syntax:**
```text
:IaML.MenuConfig.Profile.
```
* **Purpose:** Marks the start of an IaML MenuConfig profile document.
* **Attributes:** None.
* **Content Model:** Followed by profile identity metadata and one or more `:Menu.` sections.

### 3.2 `:Profile.Identity.` *(Profile Metadata Element)*
**Syntax:**
```text
:Profile.Identity. "<profile_name>"
```
* **Purpose:** Declares the human- or tool-readable identifier for the `.mcfg` profile.
* **Attributes / Arguments:**
  * `<profile_name>` *(Required, quoted string)*: Name of the menu configuration profile (for example, `"IaOS-WB_Menu_Editing"`).
* **Runtime Notes:** Emitted as `McfgEvent::ProfileIdentity` during Pass 1 scanning.

### 3.3 `:Menu.` *(Top-Level / Hierarchical Menu Element)*
**Syntax:**
```text
:Menu. "<menu_path_or_label>"
```
* **Purpose:** Defines a menu group in the runtime menu bar (`#mcfg-runtime-menus`).
* **Attributes / Arguments:**
  * `<menu_path_or_label>` *(Required, quoted string)*: Display label for the menu. Supports `>` path delimiters (for example, `"Guides > Manuals"`) to build nested branch nodes in `buildMenuTree`.
* **Content Model:** Contains zero or more `:Item.` elements.

### 3.4 `:Item.` *(Menu Item Element)*
**Syntax:**
```text
:Item. "<item_label>"
```
* **Purpose:** Defines an entry inside the active `:Menu.`. An `:Item.` can act as a direct action button, a visual separator, or a flyout sub-menu trigger when followed by `:SubItem.` elements.
* **Attributes / Arguments:**
  * `<item_label>` *(Required, quoted string)*: Visible label shown on the menu button.
  * **Separator Convention:** Labels that are empty or consist of three or more separator characters (`-`, `─`, `═`)—or have `action_value === "spacer"`—render as a horizontal divider (`.mcfg-sep`).
* **Content Model:** Optional `:Shortcut.`, optional `:Action. ->`, and zero or more `:SubItem.` elements.
* **Authoring Note:** If an `:Item.` is intended to open a flyout sub-menu (`:SubItem.`), avoid placing a direct `:Action. ->` on the parent `:Item.` itself unless you want a parent action present; pure sub-menu headers should rely on their `:SubItem.` children.

### 3.5 `:SubItem.` *(Nested Flyout Sub-Menu Item Element)*
**Syntax:**
```text
  :SubItem. "<subitem_label>"
```
* **Purpose:** Adds a child entry to the `sub_items` list of the preceding `:Item.`. When an `:Item.` has one or more `:SubItem.` entries, the parent item renders as a sub-menu trigger (`▸`) in `.mcfg-sub-trigger` styling and opens a flyout menu (`ul.mcfg-submenu`).
* **Attributes / Arguments:**
  * `<subitem_label>` *(Required, quoted string)*: Label displayed inside the flyout sub-menu.
* **Content Model:** Optional `:Shortcut.` and optional `:Action. ->` scoped to that `:SubItem.`.

---

## 4. Item & Sub-Item Modifiers (Attributes / Clauses)

### 4.1 `:Shortcut.` *(Keybinding Hint Attribute)*
**Syntax:**
```text
:Shortcut. "<key_combination>"
```
* **Purpose:** Specifies a shortcut label displayed on the right side of the menu button (for example, `"Ctrl+O"`, `"Ctrl+Shift+S"`).
* **Attributes / Arguments:**
  * `<key_combination>` *(Required, quoted string)*: Textual shortcut hint rendered in the UI.

### 4.2 `:Action. ->` *(Action Binding Clause)*
**Syntax:**
```text
:Action. -> :<ActionVerb>. [ "<action_value>" ]
```
or for direct native helper invocations:
```text
:Action. -> :<helperName>([<args>]) [ "<default_dir_or_arg>" ]
```
* **Purpose:** Binds an executable command, template insertion, prompt dispatch, guide viewer launch, shell command, or ZorroV operation to an `:Item.` or `:SubItem.`.
* **Action Verb & Value:**
  * **Action Verb:** Normalized by stripping leading/trailing colons and trailing periods (for example, `:TextInsert.` normalizes to `TextInsert`).
  * **Action Value:** Optional payload string following the verb (supports `\n` and `\t` escape normalization).

---

## 5. Supported Action Verbs & Native Helpers

### 5.1 Editor & File Actions
| Syntax Form | Behavior | Arguments / Payload |
| :--- | :--- | :--- |
| `:loadEditorFileNative().` | Opens the native file picker to load a file into the Composer Matrix (`#editor-input`). | Optional starting directory/path string (e.g., `"menus"`). |
| `:saveEditorFileNative(false).` | Saves the current Composer Matrix buffer to its active path, or opens the save dialog if no path is set yet. | Optional suggested directory/path string (e.g., `"menus"`). |
| `:saveAsEditorFileNative(true).` | Forces the native Save As dialog to write the Composer Matrix buffer to a chosen path. | Optional suggested directory/path string (e.g., `"menus"`). |

### 5.2 Composer Matrix & Model Actions
| Syntax Form | Behavior | Arguments / Payload |
| :--- | :--- | :--- |
| `:TextInsert.` | Expands template placeholders and inserts/replaces text in the Composer Matrix (`#editor-input`) without sending to the model. | Template string (supports `\n`, `\t`, and template placeholders). |
| `:RunPrompt.` | Expands the template into the Composer Matrix and dispatches it through the execution pipeline (`executeInput`). | Prompt or `.iaml` envelope template string. |
| `:AiOS.ModelSwap.` / `:Ia.ModelSwap.` | Switches the active model selection (`#model-selector`) and logs the change to the Human Stream. | Model identifier string. |

> **Workflow Note on Composer Matrix vs. Direct Dispatch:** Use `:TextInsert.` when you want a complete `.iaml` document placed into the Composer Matrix so you can inspect or fill in `:Ia.eHum.` before sending. Use `:RunPrompt.` only when immediate dispatch is desired.

### 5.3 Guide, Shell, and ZorroV Actions
| Syntax Form | Behavior | Arguments / Payload |
| :--- | :--- | :--- |
| `:Guide.Open.` | Opens or focuses the `IaMLGuide` viewer window at the specified guide and optional node. | `"<GuideFile.guide>"` or `"<GuideFile.guide>#<NodeId>"` / `"<GuideFile.guide>\|<NodeId>"`. |
| `:System.Shell.` / `:SystemShell.` | Executes a shell command in the workspace root directory and prints output or errors to the Canvas Viewer. | Shell command string (e.g., `"explorer menus"`). |
| `:Zorro.Hotplug.` / `:ZorroV.Hotplug.` / `:ZorroV.` | Inspects a workspace folder/path or runs a stdio JSON-RPC payload against a target binary. | `"<relative_path>"` or `"<binary_path>\|<json_rpc_payload>"`. |
| `:ZorroV.MCP.` | Runs an MCP stdio tool binary with a JSON-RPC request line and displays the structured result in the Canvas Viewer. | `"<binary_path>\|<json_rpc_line>"`. |
| `:SubMenu.Dynamic.` / `:SubMenu.` | Invokes a Tauri command to list entries and renders quick-action buttons in the Canvas Viewer. | `"<invoke_cmd>\|:<ActionVerb>."` (defaults to `list_iaml_guides\|:Guide.Open.`). |

---

## 6. Template Placeholders in `expandMenuTemplate`

When `:TextInsert.` or `:RunPrompt.` expands a template string, the following placeholders are substituted at runtime:

* `{{Cursor:Selection}}` — Replaces the placeholder with the currently selected text in `#editor-input` and positions the cursor right after the inserted selection.
* `{{SELECTION}}` — Inserts the currently highlighted text from `#editor-input` without moving the cursor marker.
* `{{ACTIVE_MODEL}}` — Inserts the currently selected model name from `#model-selector` (falling back to `"local-llm"`).

---

## 7. Complete Annotated Example

```text
:IaML.MenuConfig.Profile.
:Profile.Identity. "IaOS-WB_Menu_Editing"

:Menu. "File Ops"
  :Item. "Load .mcfg from menus/..."
    :Shortcut. "Ctrl+O"
    :Action. -> :loadEditorFileNative(). "menus"

  :Item. "Guides & Manuals"
    :SubItem. "Open MenuConfig Authoring Guide"
      :Action. -> :Guide.Open. "IaOS_MenuConfig Editing.guide"
    :SubItem. "Open IaML QuickStart Guide"
      :Action. -> :Guide.Open. "IaML_QuickStart.guide"

  :Item. "---"

  :Item. "Save .mcfg to menus/"
    :Shortcut. "Ctrl+S"
    :Action. -> :saveEditorFileNative(false). "menus"

:Menu. "MCFG Lint & Docs"
  :Item. "Insert Audit Envelope into Composer"
    :Action. -> :TextInsert. "::System.Context.\n  :Ia.Doc.Head.\n    :Title. 'MCFG Syntax & Escaping Audit'\n    :TargetModel. '{{ACTIVE_MODEL}}'\n  :eIa.Doc.Head.\n  :Ia.Doc.Body.\n    :Ia.eHum.\n      {{Cursor:Selection}}\n    :eIa.eHum.\n    :Ia.Inst.\n      Audit the .mcfg profile in :Ia.eHum. for escaping, quoting, and action syntax issues.\n    :eIa.Inst.\n  :eIa.Doc.Body.\n:eSystem.Context."
```