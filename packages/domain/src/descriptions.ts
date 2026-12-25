import { conflict } from "./command-kit";
import { maxDescriptionLength } from "./limits";
import { exceedsLength } from "./names";
import { failure, type Failure } from "./outcomes";

/** The refusal of a description over the limit (FR-03.5, TS-18). Clients check it too, with these words. */
export const descriptionTooLong = `Descriptions can be at most ${maxDescriptionLength.toLocaleString("en")} characters.`;

/**
 * Why `text`, already trimmed, can't describe an album, folder or list, if it can't (FR-03.5, TS-18). Empty text clears the
 * description. Clients check it before sending too, with the same words.
 */
export function descriptionProblem(text: string): Failure | undefined {
  if (!exceedsLength(text, maxDescriptionLength)) return undefined;
  return failure("validation_failed", descriptionTooLong, [
    { path: "args.description", message: `At most ${maxDescriptionLength} characters` },
  ]);
}

/** Blank descriptions clear the value (FR-03.5). */
export function descriptionValue(text: string | null) {
  return text?.trim() || null;
}

/** One limit, clearing rule and field-level comparison for all descriptions (FR-03.5, TS-21). */
export function descriptionEdit(input: string | null, current: string | null, base: string | null) {
  const value = descriptionValue(input);
  const problem = descriptionProblem(value ?? "");
  if (problem) return problem;
  return current === base ? { value } : conflict("description", current, value, base);
}
