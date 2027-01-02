# Tonaris for macOS and Linux

The creator approved these three views in #721. See [the design spec](design-spec.md#desktop-app) for the numbered rules. Measurements use logical pixels at the system scale.

## DS-130. Window

Keep the web workspace and its controls wherever they fit the desktop. Use Panorama (1) for the list heading and Grid, Library table (2) for Rows, and Cover focus (3) for Gatefold. A layout belongs to a view. Entering Edit keeps that layout. Use the five tilted ellipses of Chorus and pale lettering on graphite in all three.

| Launch size | Sidebar | Middle pane | Right panel |
| --- | --- | --- | --- |
| `--compact` 960 × 680 | 200, can collapse | 760 | 380 drawer above the view |
| First launch 1280 × 800 | 240 | 660 | 380 |
| `--wide` 1728 × 1080 | 240 | 1108 | 380 |

- Restore ordinary window bounds on an available display. The launch flags override the saved size for that run. Use the actual content width for layout. Keep at least 440 for the middle pane when docking. Clamp the sidebar to 200–360 and the panel to 320–560. When the user resizes the window, shrink the sidebar first, then the panel. Keep preferred widths for the next expansion.
- At 1100 and above, reserve the panel for editable lists in both modes until the person hides it from the toolbar (#768). When the wide dock is hidden or the window is below 1100, slide temporary details over the right edge on request so the collection keeps its layout. Below 760, put the sidebar in a left drawer. Show one drawer at a time. Return focus to the trigger on close. A divider has a 1 px rule, an 8 px hit area, an arrow-key step of 16 and a double-click reset.
- Pin a 52 px strip across the top. On macOS keep the native traffic lights, their clear space and the system window menu. Use Tonaris, File, Edit, View, Window and Help in the menu bar. On Linux respect the compositor's decorations. With client decorations, use the platform placement for window controls. Keep only the unused strip draggable. Double-click follows the platform setting.
- From left to right, place sidebar toggle, Back and Forward, path, search, sync state, View/Edit, Display, Add albums when applicable and the panel control. Measure the full path in the space left by the other controls. When it overflows, keep the current location and as many parents as fit. The ellipsis and current name open the complete path. Keep mode and Display on screens where they apply. Use overflow for secondary actions. *As built in #768,* on a wide editable list the panel control hides or reopens the docked column and saves that choice on this device for new visits; elsewhere it toggles a temporary panel without changing the saved dock choice.
- Notices float below the strip. Anchor action toasts at the foot of the middle pane. A longer message wraps in its own layer. Keep the focused control visible and leave the toolbar, first row and scroll position alone.

## DS-131. Theme and type

Use `packages/ui/src/styles/tokens.css` and its OKLCH conversion in `color.ts` as the color source (DS-10 to DS-14). The table shows rounded sRGB for review. Only the theme adapter holds color values. Start with `gpui_cn::ThemeConfig` in dark mode. Its derived shades vary with contrast, so supply explicit Tonaris roles to components where a derived shade differs. Keep the controls in dark mode even when the OS switches.

| Tonaris role | sRGB | Native use |
| --- | --- | --- |
| `bg.app`, `bg.panel` | #101012, #171719 | Theme surface and sidebar, then toolbar, canvas and inspector |
| `bg.raised`, `bg.hover`, `bg.selected` | #1f1f22, #27272a, #2c2c30 | Popovers and dialogs, pointer hover, current row |
| `fg.primary`, `fg.secondary`, `fg.tertiary`, `fg.disabled` | #f4f3f0, #c5c5c9, #a1a1a6, #5a5a5e | Theme ink, metadata, hints, inactive controls |
| `border.subtle`, `border.strong` | #303032, #757579 | Separators, controls on hover and resize handles in use |
| `accent.solid`, `focus`, `accent.soft` | #cfd4e1, #cfd4e1, same at 12% | Theme accent, 2 px keyboard ring with 2 px gap, remote change flash |
| `accent.fill`, `fg.on-accent` | #e8e6e2, #101012 | Primary action and label |
| `status.success`, `status.warning`, `status.danger`, `status.info` | #43c07a, #edb345, #f05653, #5eade2 | Success, warning, destructive and information symbols, each with a neutral label |
| `folder.red`, `folder.orange`, `folder.amber`, `folder.green` | #f2716a, #f59145, #eab946, #65c67d | Container icons and map branches |
| `folder.teal`, `folder.blue`, `folder.violet`, `folder.pink` | #43c3c3, #5da6ef, #a98cf4, #ec7db5 | Same uses, in palette order |

Use `bg.field` over the panel and `border.artwork` just inside covers. Use opaque raised surfaces for menus. Put text over art on a ground that passes the contrast check even over white. Use an opaque panel behind text if needed. Use the web selection style inside branch guides and on album rows. Fill the row with `bg.selected` and increase the label weight to 550. Keep both edges plain. Keep the web outline around a selected sleeve. Keyboard focus has its own ring, independent of selection.

For the desktop token test, measure final sRGB after blending. Require 5:1 for ordinary text, 4.5:1 for selected and inverse text, and 3:1 for active boundaries, status, focus and folder icons. Check app, panel, raised, hover and selected separately. Only disabled controls are exempt. On the first four surfaces the lowest text ratio is 5.79:1. On selection it is 5.41:1. The lowest strong border is 3.03:1, the lowest status icon 4.08:1 and the primary button label 15.25:1. Test field fills and art overlays separately (DS-14).

Use bundled Inter Variable for UI, platform fallbacks for missing glyphs and natural direction for user text. Use a bundled monospaced face for years, counts and key hints. Follow DS-13 for 11/16 hints, 12/16 metadata, 13/20 body, 14/20 inputs and 15/22 section headings. Set the Panorama and Gatefold title in Iowan Old Style, Baskerville, Georgia or the system book serif at 32–48 with a line height of 1.1.

Use 4 px spacing steps, 24 px chips, 28 px toolbar and menu controls and 32 px form controls and dialog buttons. Use the same input type size for the placeholder, selection and entered text. Give multiline fields room for their rows at a 20 px line height. Keep the DS-15 radii. Use a single DS-16 shadow on floating surfaces.

For pointer actions, start the change on the first frame. If the person reverses a control, continue from its current position. Stop requesting frames when the transition ends.

| Desktop interaction | Motion | Duration |
| --- | --- | --- |
| Button press and release | Lighten the surface under the label | 70 ms |
| Checkboxes, switches and album selection | Change the check, switch position or sleeve outline | 100 ms |
| Dropdowns opened with a button | Fade in and expand the surface from its anchor | 100 ms |
| Folder disclosure | Rotate the chevron as the branch opens or closes | 120 ms |
| Segmented controls | Slide the highlight to fit the selected label | 120 ms |
| View and Edit | Slide the selection and invert the text inside it | 140 ms |
| Dialogs | Fade in and expand the surface from 98% at its center | 150 ms |
| Inspector | Slide 14 px and fade on entry and exit | 160 ms |
| Manual reordering | Move the dropped album and its displaced neighbors into place | 160 ms |
| Sidebar | Reveal or hide the saved width | 180 ms |
| Undo notices | Slide and fade in and out | 180 ms |

Keep hit targets and input focus available from the first frame. Show right-click menus, menu highlights, search results and keyboard navigation immediately. Dismiss tooltips at once. Scrolling and opening a location never replay selection effects. With Reduce Motion on, show the final state immediately. A static marker still identifies remote edits.

## DS-132. Welcome and return

Center a quiet 400 px column below the titlebar, with Chorus, Tonaris, one sentence and one primary action.

- Signed out, offer **Sign in with browser**. While waiting, show **Open browser again** and **Cancel**. On cancellation return to welcome. Explain timeouts and offer **Try again**. If the keyring is locked, ask the person to unlock it, then retry.
- When the installed version is too old, replace the workspace with **Update Tonaris**, installed and required versions and the download action. For new terms, show the version, readable terms, **Agree and continue** and **Sign out** before the first sync.
- During first sync show the current step, confirmed progress when known and retry on failure. Never show an empty collection in its place. On return restore the last accessible view, selected identity and scroll anchor. Fall back to Collection if access changed.
- When signing out would remove unsent changes or drafts, ask **Discard unsaved changes?** Give **Keep working** priority over **Discard and sign out**. Omit this warning for successful edits still waiting on the stream.
- Offline after first sync, allow the owned collection and local search. Mark the copy with the last successful sync time. Hold shared views and results until access is current. Put **Demo** beside the account name and keep it visible in the toolbar when the sidebar is hidden. Explain that demo edits last for this session. Keep demo data separate from real accounts.

## DS-133. Sidebar and paths

Show people and link icons beside shared names in the tree and collection. Dim inherited indicators. Keep the Chorus mark and Tonaris above the scrolling tree. Under the mark, show the avatar, name and a pair of chevrons in one button. Anchor its menu just below the button. Group settings, help, legal links and sign out with thin dividers. Align the icons and labels on the left. Pin Settings above Activity at the foot of the sidebar. Give the middle space to the open branch. Place Collection, Unsorted and Trash first, then the owned tree, Shared with me and its available tree, People, Invitations, Pending approvals, History and Map. Show Creator Admin only to the creator. Use live counts for Unsorted and Trash and numbered badges for pending invitations and approvals. A count of zero clears the badge.

Virtualize the visible rows across up to 10,000 containers and 32 levels. Use 28 px rows, 16 px symbols, a separate disclosure target and 12 px branch steps. Keep selection inside the branch guide. Cap indentation when the label would have less than 96 px. Keep path tooltips off sidebar rows. Show the full path in the toolbar and its keyboard-accessible path menu. Expanding preserves the active item. Opening a result expands its ancestors. Keep the saved sidebar width, collapsed state and expansions on this device. Keep the full tree open in Grid, Rows and Gatefold unless the person collapses it. The sidebar toggle restores the same branch and scroll position.

Show a container's color or its nearest ancestor's color on its symbol and map branch. The custom icon belongs only to that container. Keep a folder or list kind in the accessible name. Back and Forward restore location, selection, panel, scroll and map camera. A refreshed or reordered collection keeps the item by ID.

*As built in #760.* Select a visible parent in the toolbar to open it. The path expands again when you make the window wider or hide a toolbar control.

*As built in #726.* The native shell uses bundled Inter Variable and JetBrains Mono. Keep the Chorus mark. Show the destination immediately when navigating. The sidebar draws only visible rows. Its selected row has a plain fill and a medium label. In the tree, Left closes a folder or goes to its parent, Right opens it or reaches its first child, and Enter visits the focused location. F6 moves focus between the collection and the tree. Select the current name or press ⌘L on macOS or Ctrl+L on Linux to open the path. Use Up, Down and Enter to visit a parent.

*As built in #766.* Desktop icons use custom 24-unit drawings with open strokes, solid details and translucent planes sized for 16 px readability, matching the shared 120-icon catalog names.

The demo starts in Late night. A live account starts at Collection or its last accessible location. The toolbar and tree stay in place while switching destinations. The initial cover preview, manual entry and sort controls exercise navigation. The full browsing views belong to #727 and the album inspector to #728. The other destinations gain their own tools in the following issues.

## DS-134. Panorama, Grid and Rows

Use a broad, shallow crop above the collection. At the default size allow 130 px, with 96 in compact and 160 in wide. Put the serif name at lower left over a dark wash. Below it show count and year range, dropping the range first. Keep actions on an opaque surface. A personal header uses the chosen cover and its vertical focus from 0 (top) through 50 (center) to 100 (bottom). Fall back to the first available cover. Color only keeps the hue without the image. Use a neutral surface if no cover has a usable color. The header and panel keep this hue while albums change. Follow the header with the layout switch and the web description preview. More opens the full text.

- In Grid use square, uncropped sleeves, a faint inside edge, 12–16 px gutters and 16–24 px outer padding. Fit whole columns around a 156 px target. Put the title, artist, year and service links below, with compact release and Live labels beside the metadata. Reserve the square during loading and on failure. Use a quiet initials tile for missing art. Hover brightens the edge without lifting or scaling the sleeve.
- Use the web table in Rows. Give each 36 px row a 26 px sleeve, separate title and artist columns and aligned release, year and service columns. In a narrow pane move release and services into the panel before clipping the title. Stack the artist under the title in a taller row only if both columns no longer fit. Keep year visible. Edit reserves check and handle positions. A focused cell can open a single editor.
- Folders and Collection use Grid or Rows. Each item shows icon, name, count and a description excerpt when space permits. The root has no sharing action. Lists and Unsorted also offer Gatefold. Remember each view's choices and honor saved defaults before DS-44. An empty list offers Add albums to an editor. An empty folder offers New list and New folder. Explain how albums reach Unsorted. Show separate messages for an empty Trash, a read-only empty share, no matches and a failed load.

## DS-135. Gatefold and Display

Gatefold hides Panorama. Give one still sleeve the center of the canvas with a soft light sampled from that album. Center the serif title, artist, years and service actions below the sleeve. Keep the tree visible. Keep the List column on wide editable lists unless hidden from the toolbar (#768). Hover changes only the edge.

Anchor a live selector beneath the sleeve. Show a moving window of up to 21 covers, a full-range scrubber for longer lists, the current position and total, Previous, Next and a searchable index. Clicking, dragging along the selector, typing a position or choosing a match changes the active record in display order. Show the index and metadata immediately while art loads. Ignore late art for a different record. Previous and Next wrap. Disable stepping for one album. With no albums, replace the selector with the empty state.

**Display** opens a 304 px popover under its toolbar button or the sort control. Use the same labeled, equal-width choices as Preferences for sort, direction, grouping and layout. Offer Year, Name and Manual for albums and Name, Created and Manual for containers. Hide direction for Manual. Offer None or Release type for albums. Use the DS-43 group order with sticky 28 px count headers, skipping empty groups. Collapse groups locally. Keep Display open as you adjust choices. Arrow keys move within each group. End with **Use account defaults** and **Save as my default**. Disable each action when it would leave the view or account unchanged.

In Manual, show an insertion line and destination as the person drags a handle. Offer the same movement by keys and **Move to position**. Restrict a grouped move to the same section. Announce the resulting position. Under another sort offer **Switch to manual order**. This changes personal arrangement. Dropping on a different container is a separate action (DS-139).

*As built in #727.* The desktop reads complete views on a worker and builds the visible rows with one extra row on either side. Each personal display change goes through the normal sync queue. For folders and Unsorted, select **Edit header** in Edit to choose a cover or **Color only**. Lists use the panel in DS-136. Use **Top**, **Bottom**, **−** and **+** to adjust vertical position. Save sends only the fields changed since opening the editor.

In Manual, enter Edit to drag a card or a row’s grip. Click a grip to enter a position. In either mode, Display offers Move to position. Alt+Up and Alt+Down move one place. Hold Shift too to move to an end of the current group. In Gatefold, press / to search by artist, title or position.

## DS-136. List and Album

View starts clean. Edit shows checkboxes, manual handles and editable cells. Mark the selected segment and keep the same subtle toolbar divider in both modes. Remember mode per device. Follow DS-45 for edit intent. When leaving Edit commit valid fields. Keep an invalid field focused with its message and a discard action. Respect the current permissions in both modes.

- **List.** Keep Share for owners in the panel header. In View show the name, rendered description, Albums, Live, Years, a collapsible decade chart and Last opened. Use recording start, otherwise original year, once per album. A decade reveals its first album in the current arrangement. In Edit put Name, Description, Header and Missing details above the statistics. Show only nonzero Artwork and Link counts. Hide Missing details when both counts are zero. **Review** steps through the affected albums.
- **Album.** Replace the panel contents in place. The top strip shows position, Previous, Next and Close. Show the cover, title, artist, chronology, release and Live, formatted description, links, custom fields and list chips. Description can fill the same panel. Closing details returns to List when the column is shown, or closes the overlay when hidden (#768). **Last opened** returns to the album in that list. When there is no reserved column, show details on demand.
- **Editing.** Double-click or press Enter on an editable cell. The full form uses a title, artist credit and either an original year or recording year. An end year cannot precede its start. Include type, Live, Markdown with a character count, memberships, links and fields. Explain when a change appears in other lists. Offer an HTTPS artwork field, **Find artwork** and **Use as list header** when applicable. In the cover picker show up to eight Cover Art Archive results in two rows, with search, preview, a selection mark and **Use cover**. Keep the old image on cancel or failure.
- **Services.** Use text names and a small outbound arrow. Keep every saved link visible in the person's order. Hide only unused fields. Let people paste links from any supported service. O opens the chooser. The person picks a service each time (FR-06.3, FR-06.5). Validate one link per service. Allow a playlist as a saved link. Open Spotify, Apple Music, Qobuz and Tidal through the configured app or website. YouTube Music opens on the web. If an app cannot open, offer **Open in browser** with the corresponding canonical link.

*As built in #758.* In the List panel, edit Name and Description directly. Expand Description for longer text. Leaving a field saves it. Enter saves the name and Esc restores the focused field. The title bar holds Share and the list actions. When the list has artwork, choose a cover from the strip, drag Crop to preview the header and release to save. Color only keeps the cover choice. Auto resets the cover, crop and color preference. Below the fields, select the three summary values to show or hide Albums by decade. Select a vertical bar to reveal the first album in that decade. Switching to View during Review returns to the list summary. If a list disappears while you type, Activity keeps your unsaved text.

As built in #728 and corrected in #764, the inspector keeps its width as the person moves between a list and its albums. Enter edits the focused title in Edit. Double-click a title, artist or year to edit just that value. On narrow windows and in Gatefold the inspector opens the full form.

In Edit, selecting an album or switching modes with an album open shows the fields immediately (DS-46). Place the small cover beside Artwork URL and Find, above Title and Artist. Separate Chronology, Description, Links, Custom fields and Lists. Give Live its own switch. Accept a recording year or range in one field. Show the year used for sorting. Keep saved links compact with Replace and Remove. Show memberships as removable chips. Open the list picker with Add to list or L. When an album is visible, pasting service links outside a text field updates that album with one Undo for the batch. Show Added, In lists and Links at the end of the panel.

Save a text field on blur or Enter. Description accepts line breaks and saves on blur or the platform submit shortcut. Esc restores the focused field. Keep invalid text with its error and block navigation until corrected or canceled. Apply release type, Live, chosen covers and membership changes immediately. Keep header and deletion actions beside album navigation. No extra edit step or form footer.

## DS-137. Search and Map

Open a centered 600 px palette near the top. Focus the 40 px search field. Use 15/22 text and align the search icon and query with the result icons and titles. Show ranked owned matches immediately, grouped with up to eight preview items and **Show all** for full results. Follow FR-12 for matching. Exclude Trash and descriptions. Add authorized shared results after about 150 ms of quiet typing. Drop stale results. Label local-only search offline. Include kind, path and owner where needed. Enter opens the focused choice. Prefix `>` for available commands, their shortcuts and destinations. Show why a command is unavailable when useful.

Map fills the middle pane with a radial GPUI canvas. The avatar opens Collection. Follow tree order and inherited colors. Retain the folder's total list count in either state of **Show lists**. Start with folders. Remember the choice locally per account. In a folder containing only lists, show them temporarily. Search the visible subtree and highlight a match and its path. Keep labels readable on zoom by prioritizing the focus path and revealing dense labels on demand.

Drag empty space to pan and zoom around the pointer with the wheel or pinch. Provide zoom buttons and Fit. Selecting a folder centers its branch. Selecting the center opens it. A list opens directly. Restore an ancestor with the path and the previous camera with Back. Keep the camera stable through live changes.

As built in #732, the search palette keeps the tree visible behind it. Use ↑ and ↓ to move between results, Enter to open one and Esc to dismiss. **Show all** expands that group in place. Open an album with ⌘Enter or Ctrl+Enter to give it the full workspace next to the tree. Press **?** in the workspace for the shortcut list.

In Map, press /, ⌘F or Ctrl+F to search. Use ↑ and ↓ to move between matches and Enter to follow a branch. Outside the field, arrows move between nodes, Shift+arrows pan, + and − zoom and 0 fits the map. A focused folder stays centered if it empties. Deleting that folder returns to the whole map.

## DS-138. Add albums

Use one 560 px dialog with a destination picker and Links, Album list and Manual tabs. Start at the current list or Unsorted when allowed. In a share, stay inside the editable branch. Paste in the collection opens the matching tab. Paste in an input edits the input.

- **Links.** Accept one link per line, up to 200. Validate before submission. Show progress and a result per link, including reuse, restoration, already present and rate limits. A playlist is ineligible for capture. Keep unresolved links through close and restart.
- **Needs input.** For a match, show candidates with cover, artist, title, year and an existing-album label. **None of these** opens details. Carry the original link and available hints into the form. Keep each decision with its original report.
- **Album list.** Accept pasted or dropped Tonaris JSON. Check the whole document and identify the first invalid album. Show a checklist with all selected, mark existing memberships and show the selected count on the action.
- **Manual.** Use the Album form (DS-136). Links are optional. Keep entered values when a lookup or save fails. Ask before discarding a draft.

As built in #729, Results groups additions by batch and keeps outstanding decisions available after restart. New matches use the title the server supplies. A match already in the collection can also show the local artwork, artist and year. Closing the dialog retains each draft and destination in the window. Clear asks before discarding it. Results shows failed artwork, links or fields even when the album saved. Retry keeps the submitted values. A failed lookup can open Manual with the original link. When a saved link differs, keep it or use the pasted link. Demo mode allows manual additions. Capture and import need an account.

## DS-139. Folders, lists and Trash

Create and rename in place. Show name, parent, Markdown description, a palette with Clear and the inherited color, and a searchable 120-icon grid. Start with suggestions from the path. Match genres, moods, decades and subjects. Clearing restores the regular folder or list symbol. Explain a duplicate name, excessive depth or collection limit beside the choice.

**Move to** shows a searchable hierarchy with disabled invalid destinations. Apply the same checks to drops. Show the sharing preview before applying a move and confirm a change in audience. Show owners who gains or loses access and which direct shares remain. For editors say only "Who can see it changes" or "Sharing unchanged" (DS-69). Drag an album to another list to add it. Holding Option or Alt moves it instead. **Add to list** offers the same destination choices.

Removing a membership offers Undo. For a folder deletion, name the folder, descendants and sharing impact and explain where albums remain. Confirm collection-wide album deletion separately. Use the share-specific scope for editors (FR-07.21). Preserve the web Undo behavior for a list (DS-50).

Filter Trash by name. Show each recoverable unit, contents, deletion date, expiry and former folder. Mark a parent still in Trash. Restore asks for an active destination when the parent is missing and a new name or destination on a collision. Preview inherited access and any direct shares that will resume before recovering a container or album. On a duplicate release, pause and show both albums (DS-56). Focus **Keep the active album**. Offer **Delete the active album, then restore** with confirmation before retrying. Cancel leaves both records untouched. Report skipped memberships. Confirm permanent removal with the selection count, including **Clear all Trash**. Show progress across batches.

Show an ellipsis in place of the count on hover or keyboard focus. Open the same menu from the ellipsis, right-click or Shift+F10. Anchor it to the row and flip it above when needed. Group creation, editing and deletion as in DS-27. Show shortcut hints, a checked Color submenu and a red Delete action. Highlight the row under the pointer immediately. Keep the swatches open briefly when the pointer moves diagonally toward them. Keep the current view in place. The inspector still offers the full details form.

Follow DS-27 for the 480 px icon picker. Give the search field initial focus. Keep the heading, field and hint in place while the results scroll. Choosing an icon from the row menu applies it immediately. Inside a form, return the choice to the draft. Move to and tree drops share the same checks. If the sharing preview fails, the dialog warns that access may change. In Trash, Review restore reopens outstanding choices. Permanent removal requires confirmation. The demo keeps deleted records in memory until the window closes.

## DS-140. Sharing, invitations and people

The owner's **Share** dialog shows a display-name prompt when required, then a person or email picker, Can view or Can edit, delivery status and retry. Separate invitations and direct grants from inherited access. Explain which other routes remain after a revocation. Put the guest link switch and Copy link together. Explain who keeps access after turning it off. Before sending or enabling access, explain that viewers see no custom fields and editors see them all. Folder access includes current and future descendants. Anyone with the link can view. Before granting Can edit, describe what the editor can change and what stays with the owner.

Show saved shares with owner, role, access route and availability. Invitations have Accept and Decline. People shows recent connections, a filter and each person's profile with About, up to four favorite albums and shares in each direction. **Stop sharing with a person** confirms the outgoing invitations they lose, including those in Trash. **Remove from People** hides the person from the page and suggestions without revoking access.

- **View only** replaces the mode switch with the owner and role. Keep personal display and arrangement. Hide custom fields.
- **Can edit** identifies the owner throughout the shared workspace. Limit the tree, breadcrumbs, lookups, membership chips and all previews to accessible locations. Allow the owner's field values. Hide field definitions management, access controls and the owner's Trash. Block moving or deleting the shared root. On lost access remove the contents and explain what happened.
- **Copy to my collection** previews the destination, reused albums, field differences and limits before copying. Ask about naming conflicts and show a result. The original stays in Shared with me.

As built in #734, select **Share** in an owned folder or list to invite a member or manage a guest link. Choose **Invitations** to accept or decline. Under **Shared with me**, paste a guest link, open a reference, preview a copy, leave an invitation or remove a reference. **People** filters recent contacts and opens their profiles.

Inside a share, the toolbar names the owner and role. An editor uses the same inspector and Add albums dialog. The destination picker shows only locations inside the share. The editor can undo a deleted list or folder in place. Only the owner can restore albums from Trash. The signed-in person keeps their own layout and sorting.

## DS-141. Save state, conflicts and History

When sync is current and the queue is empty, leave the toolbar clear. Activity shows **Up to date**. Use the toolbar to show Connecting, Reconnecting, Catching up with a count, Offline and changes in progress or needing review. Selecting a status or Activity opens a popover. Keep the underlying selection and scroll position. Open the full report from the popover for pending work or failures. Keep confirmation quiet (DS-80). While offline show **Queued on this device** for local edits. Distinguish pending from unconfirmed with a clock or question mark and a text explanation. Show failures and conflicts until resolved. A remote edit highlights only the changed value.

- Open conflicts in a right drawer. For each field show the original, current and attempted values. Offer **Keep current** and **Apply mine**. If the current value changed again, refresh the comparison. Keep unresolved work across restarts.
- Failure cards show the reason, input, Retry and Dismiss. Follow DS-84 for report order and counts. Close a successful batch automatically. Retain the report for decisions, conflicts, failures and skips. Reconcile unconfirmed items before offering retry. Update the original report when retrying eligible failures or skips.
- History groups the last 30 days by batch with older pages on demand. A separate 24-hour organization view shows paths and list sizes, including empty lists. Mark gaps. Let the owner check eligible changes, preview undo and confirm. Explain unavailable actions, later edits and individual outcomes.

As built in #733, select the connection status to open Activity. **Show input** reveals a failed attempt. Retry keeps the original comparison values. For moves, restores and deletions, return to the original screen to check the current impact. Opening Activity from a shared list includes that share’s pending edits while access remains active. A conflict opens on the right. **Apply mine** uses the values just reviewed. If another edit arrives, **Review again** shows the new comparison. **Keep current** dismisses the attempt. Album details use the space alongside the cover for the comparison markers and metadata when the album opens on its own.

In History, choose **Recent changes** or **24 hours ago**. Select changes from one batch, then **Review undo**. **Undo selected** checks each target again. If the reply goes missing, **Retry undo** checks the same request, even after restarting the app.

## DS-142. Settings and fields

Open Settings at Preferences with six sections in keyboard order. Keep the section title and a row of tabs above the scrolling form. Underline the active tab. When the tabs no longer fit, open a section menu from the title. Keep preference fields in a 384 px column with labels above the controls. Use switches for service visibility, drag handles, Option/Alt+Up/Down and aligned arrows for ordering.

1. **Preferences** sets sort, direction, grouping, layout and service choices, including service order, which empty fields to show and whether links open in an app or browser.
2. **Profile** shows display name, automatic or chosen avatar hue, About with a 160-character counter and up to four favorites. Explain why the display name must stay filled while sharing.
3. **Custom fields** lists up to 50 definitions with active and Trash counts. Edit names and options here. Show why a type change is unavailable or which options it discards. Allow up to 100 unique choices. For removing an option in use or deleting any field, show current impact and confirm. Ask again if the impact changes.
4. **Data** shows usage, then Export. Use the system Save dialog, show download progress and report the retry time at the hourly limit.
5. **Connections** shows AI clients, mode, creation, last use, setup and Revoke. Keep desktop sign-ins separate.
6. **Account** lists passkeys with rename and removal. Open web Settings to register one. Show both steps for email change. Keep deletion separate, offer export and show progress after confirmation. Warn about unsent edits before sign-out. Put Terms and Privacy in the account menu and welcome screen.

As built in #735, the name and About save when you leave the field. Picking a color saves it immediately. **Download your data** saves a ZIP to the location you choose. Activity shows progress while you use other sections. An interrupted download leaves any existing file intact. To register a passkey, open web Settings from Account and return here to manage it. Connections lists AI clients. The list of other signed-in apps awaits #530.

In Album, unused fields appear in **Add field**. Applied fields show a value or **Empty**. Show unresolved values as unknown. Clearing a value keeps its field. Removing the field clears its value and returns it to Add field. Provide a text area with counter, decimal input, date picker, Yes or No, single choice and multiple choice.

As built in #731, expand a field in Settings to add, rename or remove options. **Edit** opens the name and type together. Usage includes empty fields. If the affected albums change, **Review again** gets a new count before you confirm. In Album, switch to Edit and choose **Add field** to see unused definitions. As built in #764, edit applied values in the album panel. Leaving the field saves text, numbers and dates. Choices take effect immediately. To keep an empty field, delete the text or clear the selection. The × removes the field from the album and offers Undo. Type a date as YYYY-MM-DD or pick a day in the calendar. With Can edit access, the inspector reads the owner’s definitions and saves values to that share. Viewers see neither definitions nor values.

## DS-143. Approvals, proposals and Creator Admin

**Pending approvals** opens a queue and review panel. Name the connected app, exact targets, sharing effects, recoverability and time left before Approve or Decline. Block expired decisions. A private **Proposals** link opens a separate, initially unchecked list with before and after values, dependencies, expiry, Discard and an action showing the number chosen. Show per-change outcomes, including conflicts. Keep private review links scoped to the intended account.

Put **Creator Admin** behind the creator role. Admissions shows Pause or Resume and actions to issue, resend and revoke invitations. Members shows active recovery and actions to begin or cancel an email recovery. Operations lists recent failed jobs and a clearly labeled action to send a redacted test error. Keep these controls out of ordinary account menus and search results.

As built in #735, paste a private link into **Pending approvals** to open a proposal or approval on the same server. Choose each change you want to apply, including its prerequisites. Nothing is selected initially. Creator Admin uses the same section navigation as Settings.

## DS-144. Keyboard and focus

Register one action for each command. Use it in menus, shortcut help, the palette and the corresponding control. Label icon buttons, expose expansion and selection separately and give each interactive item a visible focus treatment. Tab and Shift+Tab move between form controls, including multiline fields. Keep the focused control in view. Announce mode changes, moves and failures without moving focus.

| Action | macOS | Linux |
| --- | --- | --- |
| Search or commands, toggle palette | ⌘K | Ctrl+K |
| Keyboard reference | ? | ? |
| Back, Forward | ⌘[ and ⌘] | Alt+Left, Alt+Right |
| Sidebar | [ | [ |
| Focus the next or previous pane | F6, Shift+F6 | F6, Shift+F6 |
| Collection, Unsorted, Trash, Settings | G then H, U, T or S | G then H, U, T or S |
| Settings, then sections in DS-142 order | ⌘, then ⌘1–⌘6 | Ctrl+, then Ctrl+1–Ctrl+6 |
| View or Edit, Display | E, V | E, V |
| Add albums, paste links or an album list | C, ⌘V | C, Ctrl+V |
| New list, new folder | N, Shift+N | N, Shift+N |
| Open sidebar row menu | Shift+F10 | Shift+F10 |
| Rename or edit title | F2 | F2 |
| Open, select, extend | Enter, X, Shift+Up/Down | Enter, X, Shift+Up/Down |
| Move in a grid, previous or next row | Arrows, K or J | Arrows, K or J |
| Row ends, collection ends | Home/End, ⌘Home/End | Home/End, Ctrl+Home/End |
| Move one place, move to start or end | ⌥Up/Down, ⌥Shift+Up/Down | Alt+Up/Down, Alt+Shift+Up/Down |
| Move to, add to list, choose service | M, L, O | M, L, O |
| Share | Shift+S | Shift+S |
| Remove membership or delete container | Backspace | Backspace |
| Ask to delete an album, restore in Trash | ⌘Backspace, R | Ctrl+Backspace, R |
| Gatefold previous, next, ends, index | Left/K, Right/J, Home/End, / | Left/K, Right/J, Home/End, / |
| Map search, zoom, fit | /, + or −, 0 | /, + or −, 0 |
| Submit form or open a standalone search result | ⌘Enter | Ctrl+Enter |
| Cancel or close the top layer | Esc | Esc |

Resolve each key once in the innermost GPUI context. Preserve platform text editing, composition and system window commands.

- **Dialog** traps Tab and Shift+Tab. Focus the first field or the safe action. A menu or palette uses arrows and Enter. Keep menus compact, with 28 px rows and no repeated heading. Center forms over a dimmed workspace. Place search near the top with key hints below the results. Esc dismisses one layer and restores its opener or the nearest surviving row. A nested input keeps editing keys. Never forward a key from a modal to the collection.
- **Input** owns printable characters, clipboard commands, arrows, deletion and undo. Outside a modal allow the palette shortcut. Restore the draft, selection and insertion point on return. Esc cancels an active composition first, then the field draft. Submit only through the owning form.
- **Sidebar** uses Up and Down for visible rows, Right to expand or enter, Left to collapse or move to the parent, Home and End for the extremes and Enter to open. After applicable shortcuts, type to find a name. Combine letters typed within 700 ms and cycle matches on repeated letters. J and K are letters here. On a divider use Left and Right to resize and Home and End for both limits.
- **Workspace** owns the collection commands. Cancel the G prefix after 1.5 seconds, a focus change or Esc. With an album open, J and K follow the current order. Space or Enter toggles a focused group. In Map move between nodes with arrows, pan with Shift+arrows and open with Enter. Esc closes an inspector back to List before clearing selection. Provide menu equivalents when the OS reserves a binding.

## Checks for the native screens

These are acceptance tests for the implementation issues. The design review checks the same choices against the web app and the three numbered studies.

| Issue | Native test and expected result |
| --- | --- |
| #725, #726 | Cancel sign-in and return to welcome. Reopen a deep folder and check the visible branch and path. Announce a sync problem while typing J in a title. The letter reaches the field and the toolbar stays put. Test the DS-131 color pairs. |
| #727, #728 | Enter Edit from Grid, open an album and return to List at 1100 and 1099 px. Keep the same tile anchored. Switch to Manual and check reorder controls. Scrub to the final record in a long Gatefold list and match the sleeve, links and position. |
| #729, #730, #731 | Resolve one uncertain match in a batch without repeating successful work. Cancel recovery with a missing parent. Apply, clear and remove a field and check all three states. |
| #732 | Open search while editing and dismiss it. Restore the selection and text. Center a branch on Map and go Back to the prior camera. |
| #733 | Edit offline, reopen and check the queued marker. Retry one failed batch item and verify one change to the original report. |
| #734, #735 | Open an editable share and check its owner, role and lack of access controls. Let a pending approval expire while open and verify the action becomes unavailable. |
