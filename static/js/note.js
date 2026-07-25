import { createWorkspaceNoteAdapter } from "@rustpad/note-api";
import { startNoteEditor } from "@rustpad/note-editor";

startNoteEditor(createWorkspaceNoteAdapter());
