use std::io::{self, Write};

fn main() {
    // --- AQUÍ VA TU CÓDIGO ACTUAL ---
    println!("Hola desde Rust!");
    // --------------------------------

    // Pausa para que no se cierre la ventana al hacer doble clic
    print!("\nPresiona Enter para salir...");
    io::stdout().flush().unwrap();
    let mut entrada = String::new();
    io::stdin().read_line(&mut entrada).unwrap();
}
