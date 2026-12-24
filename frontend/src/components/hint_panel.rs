use engine::Hint;
use leptos::prelude::*;

#[component]
pub fn HintPanel(hint: Hint) -> impl IntoView {
    let example = hint.example;
    view! {
        <details class="hint-panel">
            <summary>"Show hint"</summary>
            <div class="hint-body">
                <h3>{hint.title}</h3>
                <ol>
                    {hint.steps.iter().map(|step| view! { <li>{*step}</li> }).collect_view()}
                </ol>
                <div class="hint-example">
                    <p class="hint-example-title">"Example: " {example.problem}</p>
                    <ol>
                        {example.working.iter().map(|line| view! { <li>{*line}</li> }).collect_view()}
                    </ol>
                    <p>"Answer: " <strong>{example.answer}</strong></p>
                </div>
            </div>
        </details>
    }
}
