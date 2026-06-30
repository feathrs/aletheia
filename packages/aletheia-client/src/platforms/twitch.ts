import { Namespaces, SCOPES, scopedId, type ScopedId } from '../scoped-id.js';

export interface TwitchUserOptions {
  channelId: string;
  userId: string;
  login?: string;
}

export function twitchChannel(channelId: string): ScopedId {
  return scopedId(SCOPES.TWITCH, Namespaces.twitch.channel(channelId), channelId);
}

export function twitchUser({ channelId, userId, login }: TwitchUserOptions): ScopedId {
  return scopedId(SCOPES.TWITCH, Namespaces.twitch.user(userId), userId);
}

export function twitchUserRef(
  options: TwitchUserOptions,
  attributes: Record<string, string> = {},
): { identity: ScopedId; attributes: Record<string, string> } {
  return {
    identity: twitchUser(options),
    attributes: {
      platform: SCOPES.TWITCH,
      channel_id: options.channelId,
      ...attributes,
      ...(options.login ? { login: options.login } : {}),
    },
  };
}

export function twitchChatContext(channelId: string): ScopedId {
  return twitchChannel(channelId);
}
