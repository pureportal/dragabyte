import { AuthThemeProvider } from "@pureportal/auth-react";
import "@pureportal/auth-react/styles.css";
import { ConnectAgent } from "@pureportal/integrations-react";
import { type JSX, useCallback, useEffect, useState } from "react";
import { openAgentLink, readAgentServer, type AgentServer } from "./api";

const theme = { accent: "#22d3ee", background: "#020617", foreground: "#f1f5f9" };

const ConnectAgentView = (): JSX.Element => {
  const [server, setServer] = useState<AgentServer | null>(null);
  const [error, setError] = useState("");

  useEffect(() => {
    readAgentServer()
      .then(setServer)
      .catch((failure: unknown) => setError(String(failure)));
  }, []);

  const navigate = useCallback((href: string): void => {
    setError("");
    openAgentLink(href).catch((failure: unknown) => setError(String(failure)));
  }, []);

  return (
    <AuthThemeProvider mode="dark" dark={theme} navigate={navigate}>
      <div className="pp-screen">
        <h1>Connect an agent</h1>
        {server ? (
          <ConnectAgent slug="dragabyte" name="Dragabyte" command={server.command} args={server.args} />
        ) : null}
        {error ? (
          <p role="alert" className="mt-4 text-sm text-red-300">
            {error}
          </p>
        ) : null}
      </div>
    </AuthThemeProvider>
  );
};

export default ConnectAgentView;
