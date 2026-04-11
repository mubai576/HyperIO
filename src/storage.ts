import { invoke } from "@tauri-apps/api/core";

type JsonPrimitive = string | number | boolean | null;
export type JsonValue =
  | JsonPrimitive
  | JsonValue[]
  | { [key: string]: JsonValue };

export const storageGet = async <T>(key: string, fallback: T): Promise<T> => {
  try {
    const value = await invoke<T | null>("storage_get", { key });
    return value ?? fallback;
  } catch {
    return fallback;
  }
};

export const storageGetMany = async <T extends Record<string, JsonValue>>(
  defaults: T
): Promise<T> => {
  const keys = Object.keys(defaults);

  try {
    const values = await invoke<Partial<T>>("storage_get_many", { keys });
    return { ...defaults, ...values };
  } catch {
    return defaults;
  }
};

export const storageSet = async (key: string, value: JsonValue) => {
  await invoke("storage_set", { key, value });
};

export const storageRemove = async (key: string) => {
  await invoke("storage_remove", { key });
};
