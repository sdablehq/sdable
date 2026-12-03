export type ChatViewState = {
  anchor: { messageId: string; offset: number } | null;
  following: boolean;
  groups: Map<string, boolean>;
  items: Map<string, boolean>;
  processes: Map<string, boolean>;
  tools: Map<string, boolean>;
};

const scopes = new WeakMap<object, ChatViewState>();
const MAX_CHOICES = 512;

export function setViewChoice(choices: Map<string, boolean>, key: string, value: boolean): void {
  choices.delete(key);
  choices.set(key, value);
  if (choices.size > MAX_CHOICES) choices.delete(choices.keys().next().value!);
}

export function chatViewState(scope: object): ChatViewState {
  let state = scopes.get(scope);
  if (!state) {
    state = { anchor: null, following: true, groups: new Map(), items: new Map(), processes: new Map(), tools: new Map() };
    scopes.set(scope, state);
  }
  return state;
}
