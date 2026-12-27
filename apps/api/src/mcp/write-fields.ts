// MCP write tools for custom fields and their options (FR-03, FR-10.4).

import { z } from "zod";

import { fieldBase } from "@tonaris/db";
import { fieldTypes, maxFieldOptions } from "@tonaris/domain";

import { uuidInput as uuid } from "./results";
import {
  each,
  idempotencyKey,
  output,
  registerSingleFieldTool,
  writes,
  type WriteToolsEnv,
} from "./write-kit";

export function registerFieldWriteTools(env: WriteToolsEnv): void {
  const { server, db, userId, run } = env;

  server.registerTool(
    "create_field",
    {
      title: "Create a custom field",
      description:
        "Defines a custom field for the user's albums: text, number, date, yes/no, single choice or multiple choice, with a choice field's first options. Names are unique, ignoring case.",
      inputSchema: z.object({
        name: z.string(),
        type: z.enum(fieldTypes),
        options: z
          .array(z.string())
          .max(maxFieldOptions)
          .optional()
          .describe("A choice field's options, in order."),
        idempotencyKey,
      }),
      outputSchema: output({
        fieldId: uuid,
        options: z.array(z.object({ id: uuid, label: z.string() })),
      }),
      annotations: writes,
    },
    async (args) =>
      run("create_field", args, ({ record }) => {
        const id = record("field");
        const options = (args.options ?? []).map((label, index) => ({
          id: record(`option:${index}`),
          label,
        }));
        return each(
          [{ name: "field.create", args: { id, name: args.name, type: args.type, options } }],
          [{ fieldId: id, options }],
        );
      }),
  );

  registerSingleFieldTool(env, {
    name: "rename_field",
    title: "Rename a custom field",
    description: "Renames a custom field everywhere it is used.",
    inputSchema: z.object({
      fieldId: uuid,
      name: z.string(),
      base: z.object({ name: z.string() }).optional(),
      idempotencyKey,
    }),
    outputTarget: { fieldId: uuid },
    currentBase: async (args) => {
      const field = await fieldBase(db, { userId, fieldId: args.fieldId });
      return { name: field?.name ?? "" };
    },
    plan: (args, base) => ({
      item: { name: "field.rename", args: { id: args.fieldId, name: args.name }, base },
      target: { fieldId: args.fieldId },
    }),
  });

  registerSingleFieldTool(env, {
    name: "change_field_type",
    title: "Change a custom field's type",
    description:
      "Changes the type of a custom field no album uses, in Trash or not (field_in_use otherwise). Options stay between single and multiple choice, and are discarded for any other type.",
    inputSchema: z.object({ fieldId: uuid, type: z.enum(fieldTypes), idempotencyKey }),
    outputTarget: { fieldId: uuid },
    currentBase: async (args) => {
      const field = await fieldBase(db, { userId, fieldId: args.fieldId });
      return { type: field?.type ?? args.type };
    },
    plan: (args, base) => ({
      item: { name: "field.changeType", args: { id: args.fieldId, type: args.type }, base },
      target: { fieldId: args.fieldId },
    }),
  });

  server.registerTool(
    "add_options",
    {
      title: "Add options to a choice field",
      description: "Adds options at the end of a single- or multiple-choice field, in order.",
      inputSchema: z.object({
        fieldId: uuid,
        labels: z.array(z.string()).min(1).max(maxFieldOptions),
        idempotencyKey,
      }),
      outputSchema: output({ optionId: uuid, label: z.string() }),
      annotations: writes,
    },
    async (args) =>
      run("add_options", args, ({ record }) => {
        const options = args.labels.map((label, index) => ({
          optionId: record(`option:${index}`),
          label,
        }));
        return each(
          options.map(({ optionId, label }) => ({
            name: "field.addOption",
            args: { fieldId: args.fieldId, id: optionId, label },
          })),
          options,
        );
      }),
  );

  registerSingleFieldTool(env, {
    name: "rename_option",
    title: "Rename an option",
    description: "Relabels a choice field's option; albums that chose it keep it.",
    inputSchema: z.object({
      fieldId: uuid,
      optionId: uuid,
      label: z.string(),
      base: z.object({ label: z.string() }).optional(),
      idempotencyKey,
    }),
    outputTarget: { optionId: uuid },
    currentBase: async (args) => {
      const field = await fieldBase(db, { userId, fieldId: args.fieldId });
      const option = field?.options.find((candidate) => candidate.id === args.optionId);
      return { label: option?.label ?? "" };
    },
    plan: (args, base) => ({
      item: {
        name: "field.renameOption",
        args: { fieldId: args.fieldId, optionId: args.optionId, label: args.label },
        base,
      },
      target: { optionId: args.optionId },
    }),
  });
}
