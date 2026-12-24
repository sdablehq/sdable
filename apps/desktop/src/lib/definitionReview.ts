import { z } from "zod";

const specDocumentSchema = z
  .object({
    capability: z.string().min(1),
    content: z.string().min(1),
  })
  .strict();

const contextDocumentSchema = z
  .object({
    context: z.string().min(1),
    content: z.string().min(1),
  })
  .strict();

const fileDocumentSchema = z
  .object({
    path: z.string().min(1),
    content: z.string().min(1),
  })
  .strict();

const original = z.object({ space: z.string().min(1).optional(), version: z.string().min(1), manifest: z.string().min(1) }).strict();
const references = z.array(z.object({ original, requirements: z.array(z.string().min(1)).min(1).max(256) }).strict()).max(64);

const documentsSchema = z
  .object({
    references: references.optional(),
    proposal: z.string().default(""),
    specs: z.array(specDocumentSchema).default([]),
    contexts: z.array(contextDocumentSchema).optional(),
    design: z.string().default(""),
    tasks: z.string().default(""),
    files: z.array(fileDocumentSchema).optional(),
  })
  .strict()
  .superRefine((documents, context) => {
    if (documents.files && documents.files.length > 0) {
      const hasInternal =
        documents.proposal.trim() !== "" ||
        documents.design.trim() !== "" ||
        documents.tasks.trim() !== "" ||
        documents.specs.length > 0 ||
        (documents.contexts?.length ?? 0) > 0;
      if (hasInternal) {
        context.addIssue({
          code: "custom",
          path: ["files"],
          message: "External workflow files cannot be combined with proposal, design, tasks, Specs or Context declarations",
        });
      }
      return;
    }
    for (const field of ["proposal", "design", "tasks"] as const) {
      if (documents[field].trim() === "") {
        context.addIssue({ code: "custom", path: [field], message: "This field is required" });
      }
    }
  });

const governanceModelSchema = z
  .object({
    name: z.string().min(1),
    version: z.number().int().nonnegative(),
    digest: z.string().min(1),
  })
  .strict();

const schemaBindingSchema = z
  .object({
    schema: z.string().min(1),
    identity: z
      .object({
        source: z.string().min(1),
        version: z.number().int().positive(),
        digest: z.string().min(1),
        model: governanceModelSchema.optional(),
      })
      .strict(),
  })
  .strict();

export const definitionReviewSchema = z
  .object({
    version: z.literal(1),
    locale: z.enum(["en-US", "zh-CN"]),
    title: z.string().trim().min(1).optional(),
    destinationRef: z.string().trim().min(1).optional(),
    description: z.string().min(1),
    documents: documentsSchema,
    schemaBinding: schemaBindingSchema.optional(),
  })
  .strict();

export type DefinitionReview = z.infer<typeof definitionReviewSchema>;
