// The experiment register. Status words here are the lifecycle of the
// experiment, never a result: results come from results/*.json.
export type Phase = "reported" | "specified" | "blocked";
export interface Experiment {
  id: string;
  title: string;
  summary: string;
  phase: Phase;
  issue: number;
  note?: string;
}

export const experiments: Experiment[] = [
  { id: "BL-001", title: "Offline convergence and restart", summary: "Do real GSP replicas converge after offline writes and a restart, and does the browser build hold up?", phase: "reported", issue: 4 },
  { id: "BL-002", title: "Real browser synchronisation", summary: "Two real browsers and a real relay, repeated to measure how often it fails.", phase: "specified", issue: 10 },
  { id: "BL-003", title: "Cell persistence and portability", summary: "Does a synthetic Cell survive the move between a file and a database byte for byte?", phase: "specified", issue: 11 },
  { id: "BL-004", title: "Post-quantum encryption and integrity", summary: "Hybrid ML-KEM-768 and X25519 file encryption: round trips, tampering and downgrade.", phase: "specified", issue: 12 },
  { id: "BL-005", title: "Cell lifecycle and archival", summary: "Create, version, archive, restore and delete a Cell with history intact.", phase: "specified", issue: 13 },
  { id: "BL-006", title: "Privacy-preserving Memory derivation", summary: "Does a derived Memory leak anything from fields it should exclude?", phase: "blocked", issue: 14, note: "No implementation to test yet." },
  { id: "BL-007", title: "Honeycomb distributed participation", summary: "Nodes join, leave and rejoin a Honeycomb network.", phase: "blocked", issue: 15, note: "The implementation is private; results are published only with the owner's agreement." },
  { id: "BL-008", title: "OpenNTL adaptive communication", summary: "Does OpenNTL adapt to lossy, slow links better than a plain baseline?", phase: "specified", issue: 16 },
  { id: "BL-009", title: "Mzizi language versus handwritten Rust", summary: "The same synthetic classifier written in Mzizi and in Rust, compared on correctness and effort.", phase: "specified", issue: 17 },
];

export const REPO = "https://github.com/bundu-labs/living-lab";
