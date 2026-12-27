export interface AppLifecycle {
  isReady(): boolean;
  onLastWindowClosed(listener: () => void): Unsubscribe;
  quit(): Promise<void>;
  whenReady(): Promise<void>;
}

export type Unsubscribe = () => void;
