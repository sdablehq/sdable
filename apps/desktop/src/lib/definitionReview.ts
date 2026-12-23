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

const documentsSchema = z
  .object({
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

const delivery = z
  .object({
    plan: z.string().trim().min(1),
    materials: z
      .array(z.object({ space: z.string().min(1), version: z.string().min(1), manifest: z.string().min(1) }).strict())
      .default([]),
    requirements: z
      .array(
        z
          .object({
            key: z.string().min(1),
            content: z.string().min(1),
            scenarios: z.array(z.string()).default([]),
            versions: z.array(z.string()).default([]),
          })
          .strict(),
      )
      .default([]),
    revision: z
      .discriminatedUnion("kind", [
        z.object({ kind: z.literal("proposed"), text: z.string().min(1) }).strict(),
        z
          .object({ kind: z.literal("markdown"), path: z.string().min(1), original: z.string(), text: z.string().min(1) })
          .strict(),
      ])
      .optional(),
  })
  .strict();

export const definitionReviewSchema = z
  .object({
    delivery: delivery.optional(),
    version: z.literal(1),
    locale: z.enum(["en-US", "zh-CN"]),
    title: z.string().trim().min(1).optional(),
    destinationRef: z.string().trim().min(1).optional(),
    description: z.string().min(1),
    documents: z
      .union([
        documentsSchema,
        z
          .object({
            proposal: z.literal(""),
            design: z.literal(""),
            tasks: z.literal(""),
            specs: z.array(z.never()).length(0),
            contexts: z.undefined().optional(),
            files: z.undefined().optional(),
          })
          .strict(),
      ])
      .default({ proposal: "", specs: [], design: "", tasks: "" }),
    schemaBinding: schemaBindingSchema.optional(),
  })
  .strict()
  .superRefine((review, context) => {
    if (
      !review.delivery &&
      !review.documents.proposal &&
      !("files" in review.documents && review.documents.files?.length)
    ) {
      context.addIssue({
        code: "custom",
        path: ["documents"],
        message: "Expected workflow documents or a delivery definition",
      });
    }
  });

export type DefinitionReview = z.infer<typeof definitionReviewSchema>;
