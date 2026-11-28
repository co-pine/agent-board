import { Component, type ReactNode } from "react";

/** A render error shows what broke (and a reload) instead of a blank window. */
export class Crash extends Component<{ children: ReactNode }, { error: Error | null }> {
  state = { error: null as Error | null };
  static getDerivedStateFromError(error: Error) {
    return { error };
  }
  componentDidCatch(error: Error) {
    console.error("[agent-board] render failed", error);
  }
  render() {
    const { error } = this.state;
    if (!error) return this.props.children;
    return (
      <div className="crash" data-tauri-drag-region>
        <p className="crash-title">界面出错了</p>
        <pre className="crash-detail">{`${error.message}\n${error.stack ?? ""}`}</pre>
        <button className="btn" onClick={() => location.reload()}>重新加载</button>
      </div>
    );
  }
}
