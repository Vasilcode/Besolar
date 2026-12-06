import tailwindcss from "@tailwindcss/vite";
import node from "@sveltejs/adapter-node";
import vercel from "@sveltejs/adapter-vercel";
import { sveltekit } from "@sveltejs/kit/vite";
import { defineConfig } from "vite";

const target = process.env.BUILD_TARGET ?? (process.env.VERCEL === '1' ? 'vercel' : 'node');
if (target !== 'node' && target !== 'vercel') throw new Error('BUILD_TARGET mora biti node ali vercel.');

export default defineConfig({
    plugins: [
        tailwindcss(),
        sveltekit({
            compilerOptions: {
                runes: ({ filename }) => (filename.split(/[/\\]/).includes("node_modules") ? undefined : true),
            },

            adapter: target === 'vercel' ? vercel({ runtime: 'nodejs24.x', maxDuration: 120 }) : node(),
        }),
    ],
});
