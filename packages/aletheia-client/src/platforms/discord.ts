import { Namespaces, SCOPES, scopedId, type ScopedId } from '../scoped-id.js';

export interface DiscordUserOptions {
  guildId: string;
  userId: string;
}

export function discordGuild(guildId: string): ScopedId {
  return scopedId(SCOPES.DISCORD, Namespaces.discord.guild(guildId), guildId);
}

export function discordUser({ guildId, userId }: DiscordUserOptions): ScopedId {
  return scopedId(SCOPES.DISCORD, Namespaces.discord.user(userId), userId);
}

export function discordUserRef(
  options: DiscordUserOptions,
  attributes: Record<string, string> = {},
): { identity: ScopedId; attributes: Record<string, string> } {
  return {
    identity: discordUser(options),
    attributes: { platform: SCOPES.DISCORD, guild_id: options.guildId, ...attributes },
  };
}

export function discordChatContext(guildId: string): ScopedId {
  return discordGuild(guildId);
}
