import type { FolderView } from "@/ipc/generated/FolderView";

const key = (folder: FolderView) => folder.name.trim().toLowerCase();

export const sameName = (a: FolderView, b: FolderView) => key(a) === key(b);
