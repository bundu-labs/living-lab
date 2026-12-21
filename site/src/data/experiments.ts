import register from "./experiment-register.json";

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

export const experiments = register as Experiment[];

export const REPO = "https://github.com/bundu-labs/living-lab";
