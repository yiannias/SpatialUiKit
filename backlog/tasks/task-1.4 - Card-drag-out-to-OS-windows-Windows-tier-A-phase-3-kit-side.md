---
id: TASK-1.4
title: Card drag-out to OS windows, Windows tier A (phase 3, kit side)
status: To Do
assignee: []
created_date: '2026-11-11T05:40:00Z'
updated_date: '2026-12-24T08:55:56Z'
labels:
  - kit
  - interface
dependencies:
  - TASK-1.2
  - TASK-1.3
parent_task_id: TASK-1
priority: medium
type: feature
ordinal: 5000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
CardHost::OsWindow, classify_card_release, DWM round corners on Windows 11, saved position with monitor fallback, immediate viewport sdb:card:<id>. Depends on S4 and phase 2 translucency. Opaque windows only.
<!-- SECTION:DESCRIPTION:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
December 24: the shared card shell (2fa3a98) leaves separate OS card windows and their drag strip in SDB.
<!-- SECTION:NOTES:END -->
