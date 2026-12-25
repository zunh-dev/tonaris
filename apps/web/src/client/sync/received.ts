// TS-09 permits new entities. Keep their place in the log for the cache and other
// tabs, without sending an unfamiliar row to the stores of this build.
import { z } from "zod";

import { changeSchema } from "@tonaris/domain";

const known = new Set<string>(changeSchema.options.map((schema) => schema.shape.entity.value));

const future = z.object({
  seq: z.int().positive(),
  entity: z
    .string()
    .trim()
    .min(1)
    .refine((entity) => !known.has(entity)),
  id: z.string().trim().min(1),
  op: z.string().trim().min(1),
  data: z.record(z.string(), z.unknown()).nullable(),
  mutationId: z.uuid().nullable(),
});

const marker = z.object({ seq: z.int().positive(), ignored: z.literal(true) }).strict();
export const storedChange = z.union([changeSchema, marker]);
export type ReceivedChange = z.infer<typeof storedChange>;

export function receive(input: unknown): ReceivedChange {
  const change = changeSchema.safeParse(input);
  if (change.success) return change.data;
  return { seq: future.parse(input).seq, ignored: true };
}
