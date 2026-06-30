export const SCOPES = {
  TWITCH: 'twitch',
  DISCORD: 'discord',
} as const;

export type PlatformScope = (typeof SCOPES)[keyof typeof SCOPES];

/** Consumer-scoped identifier carried on every event and user reference. */
export interface ScopedId {
  scope: string;
  namespace: string;
  id: string;
}

export function scopedId(scope: string, namespace: string, id: string): ScopedId {
  return { scope, namespace, id };
}

export function canonical(id: ScopedId): string {
  return `${id.scope}:${id.namespace}:${id.id}`;
}

export function parseCanonical(value: string): ScopedId {
  const [scope, namespace, ...rest] = value.split(':');
  if (!scope || !namespace || rest.length === 0) {
    throw new Error(`invalid scoped id: ${value}`);
  }
  return { scope, namespace, id: rest.join(':') };
}

/** Namespace helpers keep platform-specific ID layout in one place. */
export const Namespaces = {
  twitch: {
    channel: (channelId: string) => `channel:${channelId}`,
    user: (userId: string) => `user:${userId}`,
  },
  discord: {
    guild: (guildId: string) => `guild:${guildId}`,
    user: (userId: string) => `user:${userId}`,
  },
} as const;
