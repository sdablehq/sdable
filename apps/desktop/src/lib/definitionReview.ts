import { z } from "zod";

const specDocumentSchema = z.object({
  capability: z.string().min(1),
  content: z.string().min(1),
}).strict();

const contextDocumentSchema = z.object({
  context: z.string().min(1),
  content: z.string().min(1),
}).strict();

const documentsSchema = z.object({
  proposal: z.string().min(1),
  specs: z.array(specDocumentSchema),
  contexts: z.array(contextDocumentSchema).optional(),
  design: z.string().min(1),
  tasks: z.string().min(1),
}).strict();

const governanceModelSchema = z.object({
  name: z.string().min(1),
  version: z.number().int().nonnegative(),
  digest: z.string().min(1),
}).strict();

const schemaBindingSchema = z.object({
  schema: z.string().min(1),
  identity: z.object({
    source: z.string().min(1),
    version: z.number().int().positive(),
    digest: z.string().min(1),
    model: governanceModelSchema.optional(),
  }).strict(),
}).strict();

export const definitionReviewSchema = z.object({
  version: z.literal(1),
  locale: z.enum(["en-US", "zh-CN"]),
  title: z.string().trim().min(1).optional(),
  destinationRef: z.string().trim().min(1).optional(),
  description: z.string().min(1),
  documents: documentsSchema,
  schemaBinding: schemaBindingSchema.optional(),
}).strict();

export type DefinitionReview = z.infer<typeof definitionReviewSchema>;
