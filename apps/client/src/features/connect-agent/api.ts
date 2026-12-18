import { invokeCommand } from "../../lib/tauriInvoke";

export interface AgentServer {
  command: string;
  args: string[];
}

export const readAgentServer = (): Promise<AgentServer> =>
  invokeCommand<AgentServer>("agent_server");

export const openAgentLink = (href: string): Promise<void> =>
  invokeCommand<void>("open_agent_link", { href });
