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

export const definitionReviewSchema = z.object({
  version: z.literal(1),
  locale: z.enum(["en-US", "zh-CN"]),
  title: z.string().trim().min(1).optional(),
  destinationRef: z.string().trim().min(1).optional(),
  description: z.string().min(1),
  documents: documentsSchema,
}).strict();

export type DefinitionReview = z.infer<typeof definitionReviewSchema>;
