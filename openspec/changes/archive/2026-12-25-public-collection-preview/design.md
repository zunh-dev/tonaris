## Context

The public site needs to show why someone might want a collection across listening services. A single cover does little to explain that.

## Goals / Non-Goals

Make it possible to explore the same album in several lists and see how to get started. Keep editing and playback out of the preview.

## Decisions

Render a sample library on the server. Use the existing original artwork and the Help fixtures. Load small images up front so selection does not wait for large covers. Keep selection local and show details in place. Use page anchors in place of separate tour routes.

Keep the Help search dialog and the keyboard controls. Share navigation across the index and articles, and use illustrated shortcuts for frequent tasks.

## Risks / Trade-offs

The sample can drift from the real app. Check the three layouts, the details pane and narrow screens in browser tests. Refresh the Help pictures that show the desktop sidebar. Keep the existing account menu shortcut alongside a direct Settings link so people can still follow familiar routes.
