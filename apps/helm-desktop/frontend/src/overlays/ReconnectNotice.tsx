interface ReconnectNoticeProps {
  reason: string;
  onOpenConnections: () => void;
  onDismiss: () => void;
}

/** One launch-only recovery notice for a saved connection that did not reconnect. */
export function ReconnectNotice(props: ReconnectNoticeProps) {
  return (
    <div class="statusbar__reconnect-notice" role="status">
      <span class="statusbar__reconnect-reason">{props.reason}</span>
      <span class="statusbar__reconnect-actions">
        <button type="button" onClick={props.onOpenConnections}>
          Open Connections
        </button>
        <button type="button" onClick={props.onDismiss}>
          Dismiss
        </button>
      </span>
    </div>
  );
}
