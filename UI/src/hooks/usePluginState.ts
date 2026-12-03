import { useCallback, useEffect, useRef, useState } from "react";
import {
  getPluginState,
  hasNativeBridge,
  subscribeToState,
  updateGesture,
  updateParameter,
} from "../juce";
import { defaultState, type ParameterId, type PluginState } from "../types";

export function usePluginState() {
  const [state, setState] = useState(defaultState);
  const [connected, setConnected] = useState(false);
  const gestures = useRef(new Set<ParameterId>());

  useEffect(() => {
    if (!hasNativeBridge()) return;
    let mounted = true;
    let receivedEvent = false;
    function receive(next: PluginState) {
      if (!mounted) return;
      setState((current) => {
        const parameters = { ...next.parameters };
        for (const id of gestures.current) parameters[id] = current.parameters[id];
        return { ...next, parameters };
      });
      setConnected(true);
    }
    const unsubscribe = subscribeToState((next) => {
      receivedEvent = true;
      receive(next);
    });
    void getPluginState()
      .then((next) => {
        if (next && !receivedEvent) receive(next);
      })
      .catch(() => undefined);
    const active = gestures.current;
    return () => {
      mounted = false;
      unsubscribe();
      for (const id of active) void updateGesture(id, false).catch(() => undefined);
      active.clear();
    };
  }, []);
  const setParameter = useCallback((id: ParameterId, value: number) => {
    setState((current) => ({ ...current, parameters: { ...current.parameters, [id]: value } }));
    if (hasNativeBridge()) void updateParameter(id, value).catch(() => setConnected(false));
  }, []);
  const setGesture = useCallback((id: ParameterId, active: boolean) => {
    if (active) gestures.current.add(id);
    else gestures.current.delete(id);
    if (hasNativeBridge()) void updateGesture(id, active).catch(() => setConnected(false));
  }, []);
  return { state, connected, setParameter, setGesture };
}
