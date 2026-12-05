export const APP_PAGES = [
  { id: "speak", label: "Speak" },
  { id: "documents", label: "Documents" },
  { id: "audiobooks", label: "Audiobooks" },
  { id: "profiles", label: "Profiles" },
  { id: "jobs", label: "Jobs" },
  { id: "library", label: "Library" },
  { id: "runtime", label: "Runtime & models" },
  { id: "settings", label: "Settings" },
  { id: "diagnostics", label: "Diagnostics" }
] as const;

export type AppPage = typeof APP_PAGES[number]["id"];
