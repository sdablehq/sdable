export interface ResourceTicket {
  recordPath: string;
  generation: string;
}

export interface ResourceContext {
  resourceHostPath: string;
  resourceTicket: ResourceTicket;
}
