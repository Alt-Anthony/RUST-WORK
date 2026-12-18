use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Proveedor {
    pub nombre: String,
    pub ruc: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FacturaInput {
    pub ruc_emisor: String,
    #[serde(default)]
    pub nombre_emisor: Option<String>,
    pub serie: String,
    pub numero: String,
    pub fecha_emision: String, // dd/mm/aaaa
    pub monto: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ResultadoValidacion {
    pub ruc_emisor: String,
    pub nombre_emisor: String,
    pub serie: String,
    pub numero: String,
    pub fecha_emision: String,
    pub monto: f64,
    pub estado_cp: String,
    pub estado_ruc: String,
    pub condicion_domicilio: String,
    pub valido: bool,
    pub observaciones: String,
}

#[derive(Debug, Deserialize)]
pub struct TokenResponse {
    pub access_token: String,
}

#[derive(Debug, Serialize)]
pub struct SunatConsultaRequest {
    #[serde(rename = "numRuc")]
    pub num_ruc: String,
    #[serde(rename = "codComp")]
    pub cod_comp: String, // Siempre "01" (Factura)
    #[serde(rename = "numeroSerie")]
    pub numero_serie: String,
    pub numero: String,
    #[serde(rename = "fechaEmision")]
    pub fecha_emision: String,
    pub monto: String,
}

#[derive(Debug, Deserialize)]
pub struct SunatConsultaResponse {
    pub success: bool,
    pub message: Option<String>,
    pub data: Option<SunatData>,
}

#[derive(Debug, Deserialize)]
pub struct SunatData {
    #[serde(rename = "estadoCp")]
    pub estado_cp: Option<String>,
    #[serde(rename = "estadoRuc")]
    pub estado_ruc: Option<String>,
    #[serde(rename = "condDomiRuc")]
    pub cond_domi_ruc: Option<String>,
    pub observaciones: Option<Vec<String>>,
}