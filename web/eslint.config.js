import js from '@eslint/js'
import reactHooks from 'eslint-plugin-react-hooks'
import globals from 'globals'
import tseslint from 'typescript-eslint'

const noCommentsOutsideExceptions = {
  rules: {
    'no-comments-outside-exceptions': {
      create(context) {
        const allowed = /@ts-expect-error|eslint-disable|@license|SPDX-License-Identifier/
        return {
          Program() {
            for (const comment of context.sourceCode.getAllComments()) {
              if (allowed.test(comment.value)) continue
              context.report({
                loc: comment.loc,
                message:
                  'No comments in code: rename, split or extract instead; a design rationale belongs in an ADR or an Ariane ressource.',
              })
            }
          },
        }
      },
    },
  },
}

export default tseslint.config(
  { ignores: ['dist', 'node_modules'] },
  {
    files: ['**/*.{ts,tsx}'],
    extends: [js.configs.recommended, ...tseslint.configs.strict],
    languageOptions: { ecmaVersion: 2023, globals: globals.browser },
    plugins: { 'react-hooks': reactHooks, local: noCommentsOutsideExceptions },
    rules: {
      ...reactHooks.configs.recommended.rules,
      'no-empty': ['error', { allowEmptyCatch: true }],
      'local/no-comments-outside-exceptions': 'error',
    },
  },
)
