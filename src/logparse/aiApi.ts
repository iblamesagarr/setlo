import { invoke } from "@tauri-apps/api/core";

export type AiProvider = "gemini" | "openai" | "ollama";

export interface AiConfigStatus {
  provider: AiProvider;
  model: string;
  baseUrl: string;
  autoFixOnError: boolean;
  hasApiKey: boolean;
}

export interface AiFixSuggestion {
  targetFile: string;
  explanation: string;
  originalContent: string;
  fixedContent: string;
}

export async function getAiConfig(): Promise<AiConfigStatus> {
  return invoke<AiConfigStatus>("ai_get_config");
}

export async function saveAiConfig(params: {
  provider: AiProvider;
  model: string;
  baseUrl: string;
  autoFixOnError: boolean;
  apiKey?: string;
}): Promise<AiConfigStatus> {
  return invoke<AiConfigStatus>("ai_save_config", {
    provider: params.provider,
    model: params.model,
    baseUrl: params.baseUrl,
    autoFixOnError: params.autoFixOnError,
    apiKey: params.apiKey ?? null,
  });
}

export async function clearAiApiKey(): Promise<AiConfigStatus> {
  return invoke<AiConfigStatus>("ai_clear_api_key");
}

export async function testAiConnection(params?: {
  provider?: AiProvider;
  model?: string;
  baseUrl?: string;
  apiKey?: string;
}): Promise<string> {
  return invoke<string>("ai_test_connection", {
    provider: params?.provider ?? null,
    model: params?.model ?? null,
    baseUrl: params?.baseUrl ?? null,
    apiKey: params?.apiKey ?? null,
  });
}

export async function suggestAiFix(
  targetFile: string,
  errorLog: string,
  errorLine: number | null,
  fallbackFile?: string | null,
): Promise<AiFixSuggestion> {
  return invoke<AiFixSuggestion>("ai_suggest_fix", {
    targetFile,
    fallbackFile: fallbackFile ?? null,
    errorLog,
    errorLine,
  });
}
