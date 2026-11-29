import { convertFileSrc } from '@tauri-apps/api/core';
import { AutoModel, env, FeatureExtractionPipeline, PreTrainedTokenizer } from '@huggingface/transformers';
import ortFactory from 'onnxruntime-web/ort-wasm-simd-threaded.jsep.mjs?url';
import ortBinary from 'onnxruntime-web/ort-wasm-simd-threaded.jsep.wasm?url';

export type ModelInput = { chatId: number; text: string };
export type Candidate = { chatId: number; genreId: number };
type Label = { id: number; name: string };
type Example = { genreId: number; phrase: string };

const descriptions: Record<string, string> = {
  開発: 'ソフトウェア開発、実装、Git、プログラムの不具合とテスト',
  学習: '勉強、試験対策、授業の復習、資格',
  仕事: '業務管理、顧客対応、社内会議、事務書類',
  生活: '家事、夕食の献立、暮らしと家計',
  旅行: '旅行や観光の準備、交通と宿泊先',
  創作: '物語、小説、イラスト、漫画、歌詞の制作',
};

let engine: FeatureExtractionPipeline | undefined;

export async function runClassifier(
  modelPath: string,
  items: ModelInput[],
  labels: Label[],
  examples: Example[],
): Promise<Candidate[]> {
  if (!items.length || labels.length < 2) return [];
  if (!engine) {
    env.allowRemoteModels = false;
    env.allowLocalModels = true;
    env.localModelPath = convertFileSrc(modelPath) + '/';
    env.useBrowserCache = false;
    env.useWasmCache = false;
    const wasm = env.backends.onnx?.wasm;
    if (!wasm) throw new Error('ONNX WebAssembly backend unavailable');
    wasm.numThreads = 1;
    wasm.proxy = false;
    wasm.wasmPaths = {
      mjs: new URL(ortFactory, window.location.href).href,
      wasm: new URL(ortBinary, window.location.href).href,
    };
    const modelId = 'Xenova/multilingual-e5-small';
    const readTokenizerFile = async (name: 'tokenizer.json' | 'tokenizer_config.json') => {
      const response = await fetch(`${env.localModelPath}${modelId}/${name}`, { redirect: 'error' });
      if (!response.ok) throw new Error('Local tokenizer file unavailable');
      return response.json();
    };
    const [model, tokenizerJson, tokenizerConfig] = await Promise.all([
      AutoModel.from_pretrained(modelId, { device: 'wasm', dtype: 'q8', local_files_only: true }),
      readTokenizerFile('tokenizer.json'),
      readTokenizerFile('tokenizer_config.json'),
    ]);
    const tokenizer = new PreTrainedTokenizer(tokenizerJson, tokenizerConfig);
    engine = new FeatureExtractionPipeline({ task: 'feature-extraction', model, tokenizer });
  }
  const extract = engine;
  const encode = async (texts: string[]): Promise<number[][]> => {
    const result = await extract(texts.map((text) => 'query: ' + text), {
      pooling: 'mean', normalize: true,
    });
    return result.tolist() as number[][];
  };
  const refs = await encode(labels.map(({ id, name }) => {
    const rules = examples.filter(({ genreId }) => genreId === id).map(({ phrase }) => phrase);
    return [name, descriptions[name], ...rules].join('。').slice(0, 480);
  }));
  const candidates: Candidate[] = [];
  for (let start = 0; start < items.length; start += 8) {
    const group = items.slice(start, start + 8);
    const rows = await encode(group.map(({ text }) => text));
    for (const [index, row] of rows.entries()) {
      const item = group[index];
      if (!item) continue;
      const ranking = refs.map((ref, labelIndex) => ({
        genreId: labels[labelIndex]?.id,
        score: ref.reduce((sum, value, dimension) => sum + value * (row[dimension] ?? 0), 0),
      })).sort((a, b) => b.score - a.score);
      const [first, second] = ranking;
      if (first?.genreId && second && first.score - second.score > 0.01) {
        candidates.push({ chatId: item.chatId, genreId: first.genreId });
      }
    }
  }
  return candidates;
}
